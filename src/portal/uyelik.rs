//! Üyelik akışları (spec 2026-12-19): üye ol, üye girişi, parolamı unuttum. SMS kodunu portal gönderir ve doğrular (`kod_iste`,
//! `verify`); numara doğrulanınca karar merkezindir. Kişi yalnızca merkezden dönen ad ve soyadla oturum açar.

use super::*;
use crate::uye::{self, GirisCevabi, Parola, TamamCevabi};
use sha2::{Digest, Sha256};

/// Doğrulanmış numara bu kadar saklanır: merkez kesilirse ya da yeni parola yazılırken ikinci SMS gerekmez.
const DOGRULANMIS_SN: f64 = 600.0;
/// Bekleyen koddaki parola, kodun süresinden bu kadar sonra bellekten atılır (bu arada "tekrar gönder" parolayı yeniden sormaz).
const BEKLEYEN_EK_SN: f64 = 600.0;
/// Cihaz (MAC) başına yanlış parola: bu kadar hata → 15 dakika merkeze sorulmaz.
const PAROLA_HATA_SINIRI: usize = 10;
const PAROLA_KILIT_SN: f64 = 900.0;
/// Üyelik formlarının gövde sınırı: 128 karakterlik iki emoji parola ve uzun `dst` 4096 baytı aşar.
pub(super) const GOVDE_SINIRI: usize = 16384;

/// Kod doğrulanınca ne yapılacağı (ya da doğrulanmış numaranın hangi adımda olduğu).
#[derive(Clone, Debug)]
pub(super) enum Amac {
    Kayit { ad: String, soyad: String, parola: Parola, onay: String },
    Giris,
    /// Parolamı unuttum: yeni parola henüz yazılmadı
    Yenileme,
    YeniParola(Parola),
    /// Numara doğrulandı ama üye değil: üye ol formu, yeni SMS'siz
    Uyesiz,
}

#[derive(Clone, Debug)]
pub(super) struct Dogrulanmis {
    pub telefon: String,
    pub amac: Amac,
    pub dst: String,
    pub bitis: f64,
    /// Merkez isteği sürüyor: ikinci istek (çift dokunma) sonucu bekler, ikinci kez göndermez
    pub isleniyor: bool,
}

#[derive(Debug, PartialEq)]
pub enum Kip {
    /// HTTPS hiç açılmadı: üyeliksiz SMS girişi
    Eski,
    Uyelik,
    /// Üyelik daha önce açıldı ama HTTPS şu an yok: parola http'de sorulmaz, üyeliksiz girişe de dönülmez
    Hazirlaniyor,
}

type Hatalar = Vec<(&'static str, String)>;

/// Üyelik sayfalarının ileti alanları (şablonda boş olan gizlenir).
const ILETILER: [&str; 8] =
    ["hata_genel", "hata_ad", "hata_soyad", "hata_telefon", "hata_parola", "hata_parola2", "hata_riza", "hata_sozlesme"];

fn al<'a>(form: &'a Form, k: &str) -> &'a str {
    form.get(k).map(String::as_str).unwrap_or("")
}

/// "Bocafe'de", "Starbucks'ta" (ek yazımdan; bkz. `ek`).
fn yerinde(ad: &str) -> String {
    format!("{ad}'{}", ek(ad, 'd').trim_end_matches('n'))
}

impl Portal {
    pub fn kip(&self) -> Kip {
        let isaret = Path::new(&self.cfg.main.state_root).join("uyelik-acildi");
        match (self.https_adi().is_some(), isaret.exists()) {
            (true, false) => {
                if let Err(e) = ortak::write_atomic(&isaret, b"") {
                    eprintln!("üyelik işareti yazılamadı: {e}");
                }
                Kip::Uyelik
            }
            (true, true) => Kip::Uyelik,
            (false, true) => Kip::Hazirlaniyor,
            (false, false) => Kip::Eski,
        }
    }

    fn merkez(&self) -> Option<crate::merkez::Merkez> {
        crate::merkez::oku(&self.merkez_path)
    }

    // --- sayfalar
    /// Üyelik açılmıştı ama sertifika şu an yok. Otel ve yurdun misafir kodu üyelik istemez: düğmesi kalır.
    pub(super) fn hazirlaniyor(&self, dst: &str, d: Dil) -> Page {
        Page::new("hata", vec![("mesaj", dil::m(d, "giris_hazirlaniyor").into()), ("misafir_html", self.misafir_dugmesi(dst, d))], d)
    }

    fn uye_sayfasi(&self, tpl: &'static str, mut ctx: Vec<(&'static str, String)>, hatalar: Hatalar, dst: &str, d: Dil) -> Page {
        for k in ILETILER {
            ctx.push((k, hatalar.iter().find(|(h, _)| *h == k).map(|(_, v)| v.clone()).unwrap_or_default()));
        }
        ctx.push(("dst", dst.to_string()));
        ctx.push(("dst_ek", if dst.is_empty() { String::new() } else { format!("&dst={}", pct_encode(dst)) }));
        Page::new(tpl, ctx, d)
    }

    fn sekmeler(&self, uye_ol: bool, dst: &str, d: Dil) -> String {
        let ek = if dst.is_empty() { String::new() } else { format!("&amp;dst={}", pct_encode(dst)) };
        let a = |yol: &str, ad: &str, secili: bool| {
            let s = if secili { " aria-current=\"page\"" } else { "" };
            format!("<a href=\"{}{yol}?dil={}{ek}\"{s}>{}</a>", html_escape(&self.taban()), d.kod(), dil::m(d, ad))
        };
        format!("<nav class=\"sekme\">{}{}</nav>", a("/", "uye_girisi", !uye_ol), a("/uye-ol", "uye_ol", uye_ol))
    }

    /// Ülke ve numara alanı (üç formda ortak); hata iletisi alanın altında.
    fn telefon_alani(&self, form: &Form, hatalar: &Hatalar, d: Dil) -> String {
        let hata = hatalar.iter().find(|(k, _)| *k == "hata_telefon").map_or("", |(_, v)| v.as_str());
        format!(
            "<label for=\"telefon\">{}</label>\n<div class=\"tel\"><select name=\"ulke\" aria-label=\"{}\">{}</select>\
             <input type=\"tel\" id=\"telefon\" name=\"telefon\" value=\"{}\" inputmode=\"tel\" autocomplete=\"tel-national\" \
             placeholder=\"5XX XXX XX XX\" maxlength=\"20\" required></div>\n<p class=\"hata\">{}</p>",
            dil::m(d, "telefon"),
            dil::m(d, "ulke_kodu"),
            ulkeler::options_html(form.get("ulke").map_or("TR", String::as_str)),
            html_escape(al(form, "telefon")),
            html_escape(hata)
        )
    }

    pub(super) fn uye_giris_sayfasi(&self, form: &Form, hatalar: Hatalar, dst: &str, d: Dil) -> Page {
        let ctx = vec![
            ("sekme_html", self.sekmeler(false, dst, d)),
            ("telefon_alani_html", self.telefon_alani(form, &hatalar, d)),
            ("misafir_html", self.misafir_dugmesi(dst, d)),
        ];
        self.uye_sayfasi("uye_giris", ctx, hatalar, dst, d)
    }

    /// Üye ol formu. `dogrulanmis`: numara zaten doğrulandı (telefon alanı ve sekmeler yok, yeni SMS gitmez).
    fn uye_ol_sayfasi(&self, form: &Form, hatalar: Hatalar, dst: &str, d: Dil, dogrulanmis: bool) -> Page {
        let mut ctx = vec![("ad", al(form, "ad").to_string()), ("soyad", al(form, "soyad").to_string())];
        ctx.extend(self.onay_alanlari(form, d));
        let site = &self.cfg.main.site_name;
        ctx.extend(if dogrulanmis {
            [
                ("sekme_html", String::new()),
                ("telefon_alani_html", String::new()),
                ("baslik", dil::m(d, "uyesiz_baslik").to_string()),
                ("aciklama", dil::m(d, "uyesiz_metin").to_string()),
                ("yol", "/uye-ol-tamamla".to_string()),
            ]
        } else {
            [
                ("sekme_html", self.sekmeler(true, dst, d)),
                ("telefon_alani_html", self.telefon_alani(form, &hatalar, d)),
                ("baslik", dil::m(d, "uye_ol").to_string()),
                ("aciklama", dil::f(d, "uye_ol_metin", &[&if d == Dil::Tr { yerinde(site) } else { site.clone() }])),
                ("yol", "/uye-ol".to_string()),
            ]
        });
        self.uye_sayfasi(if dogrulanmis { "uye_tamamla" } else { "uye_ol" }, ctx, hatalar, dst, d)
    }

    fn unuttum_sayfasi(&self, form: &Form, hatalar: Hatalar, dst: &str, d: Dil) -> Page {
        let ctx = vec![("telefon_alani_html", self.telefon_alani(form, &hatalar, d))];
        self.uye_sayfasi("parola_unuttum", ctx, hatalar, dst, d)
    }

    fn tekrar_sayfasi(&self, ileti: &str, d: Dil) -> Page {
        self.uye_sayfasi("uye_tekrar", vec![], vec![("hata_genel", dil::m(d, ileti).into())], "", d)
    }

    /// Kod bulunamadı, süresi doldu ya da çok yanlış girildi: akışın kendi formu (parola alanları boş).
    pub(super) fn baslangic(&self, p: Option<&Pending>, ileti: String, d: Dil) -> Page {
        let hata = vec![("hata_genel", ileti)];
        let (form, dst) = p.map_or((Form::new(), ""), |p| (Self::prefill(p, d), p.dst.as_str()));
        match p.and_then(|p| p.amac.as_ref()) {
            Some(Amac::Kayit { .. }) => self.uye_ol_sayfasi(&form, hata, dst, d, false),
            Some(Amac::Yenileme) => self.unuttum_sayfasi(&form, hata, dst, d),
            Some(_) => self.uye_giris_sayfasi(&form, hata, dst, d),
            None if self.kip() == Kip::Uyelik => self.uye_giris_sayfasi(&form, hata, dst, d),
            None => self.form_page_dil(&form, hata, dst, d),
        }
    }

    pub(super) fn kod_yok(&self, d: Dil) -> Page {
        self.baslangic(None, dil::m(d, "kod_yok").into(), d)
    }

    // --- istekler
    /// Üyelik sayfalarının ortak ön koşulu; `Err`: gösterilecek sayfa.
    fn uyelik_kosulu<'a>(&self, mac: Option<&'a str>, d: Dil) -> Result<&'a str, Page> {
        if let Some(pg) = self.hizmet_kapali(d) {
            return Err(pg);
        }
        if self.kip() != Kip::Uyelik {
            return Err(self.hazirlaniyor("", d));
        }
        mac.ok_or_else(|| self.error_page(dil::m(d, "mac_yok"), d))
    }

    /// GET /uye-ol ve /parola-unuttum. `None`: üyelik yok (HTTP katmanı ana sayfaya yönlendirir).
    pub fn uyelik_get(&self, yol: &str, ip: &str, mac: Option<&str>, dst: &str, d: Dil) -> Option<Page> {
        if self.kip() == Kip::Eski {
            return None;
        }
        let mac = match self.uyelik_kosulu(mac, d) {
            Ok(m) => m,
            Err(pg) => return Some(pg),
        };
        if yol == "/parola-unuttum" {
            return Some(self.unuttum_sayfasi(&Form::new(), vec![], dst, d)); // bağlı üye de parolasını yenileyebilir
        }
        if self.session_for(ip, mac) || self.rehome(ip, mac) {
            return Some(self.success_page(dst, d));
        }
        Some(self.uye_ol_sayfasi(&Form::new(), vec![], dst, d, false))
    }

    /// Üyelik formları. `None`: üyelik yok.
    pub fn uyelik_post(&self, yol: &str, ip: &str, mac: Option<&str>, form: &Form) -> Option<Page> {
        if self.kip() == Kip::Eski {
            return None;
        }
        let d = Self::form_dil(form);
        let mac = match self.uyelik_kosulu(mac, d) {
            Ok(m) => m,
            Err(pg) => return Some(pg),
        };
        Some(match yol {
            "/uye-giris" => self.uye_giris(ip, mac, form, d),
            "/uye-ol" => self.uye_ol(ip, mac, form, d),
            "/parola-unuttum" => self.parola_unuttum(ip, mac, form, d),
            "/yeni-parola" => self.yeni_parola(ip, mac, form, d),
            "/uye-ol-tamamla" => self.uyesiz_kayit(ip, mac, form, d),
            _ => self.yeniden_dene(ip, mac, d),
        })
    }

    /// Formdaki numara (`905…`) ya da hata iletisi.
    fn telefon_oku(form: &Form, d: Dil) -> Result<String, (&'static str, String)> {
        let ulke = if al(form, "ulke").is_empty() { "TR" } else { al(form, "ulke") };
        ulkeler::normalize_phone(ulke, al(form, "telefon")).ok_or_else(|| {
            let k = if ulke == "TR" && !al(form, "telefon").trim_start().starts_with('+') { "hata_telefon_tr" } else { "hata_telefon" };
            ("hata_telefon", dil::m(d, k).to_string())
        })
    }

    /// İki kez yazılan yeni parola; kırpılmaz ve değiştirilmez.
    fn parola_oku(form: &Form, tel: &str, d: Dil) -> Result<Parola, (&'static str, String)> {
        let p = al(form, "parola");
        if let Some(k) = uye::parola_sorunu(p, tel) {
            return Err(("hata_parola", dil::m(d, k).to_string()));
        }
        if p != al(form, "parola2") {
            return Err(("hata_parola2", dil::m(d, "parola_farkli").to_string()));
        }
        Ok(Parola::yeni(p))
    }

    /// Üye ol formunun numara dışındaki alanları. `tel` yalnızca parola kuralı için.
    fn kayit_oku(&self, form: &Form, tel: &str, d: Dil) -> Result<Amac, Hatalar> {
        let (ad, soyad, parola) = (ortak::clean_name(al(form, "ad")), ortak::clean_name(al(form, "soyad")), Self::parola_oku(form, tel, d));
        let mut hatalar: Hatalar = [
            ("hata_ad", ad.is_none()),
            ("hata_soyad", soyad.is_none()),
            ("hata_riza", al(form, "riza") != "1"),
            ("hata_sozlesme", al(form, "sozlesme") != "1"),
        ]
        .into_iter()
        .filter(|(_, kotu)| *kotu)
        .map(|(k, _)| (k, dil::m(d, k).to_string()))
        .collect();
        match (ad, soyad, parola) {
            (Some(ad), Some(soyad), Ok(parola)) if hatalar.is_empty() => {
                // kişinin gördüğü iki metnin (sayfa dilinde) özeti: neyi onayladığı sonradan gösterilebilsin
                let pm = &self.cfg.portal;
                let metin = format!("{}\n{}", self.hukuki(d, &pm.acik_riza, &pm.acik_riza_en), self.hukuki(d, &pm.sozlesme, &pm.sozlesme_en));
                let onay = Sha256::digest(metin.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
                Ok(Amac::Kayit { ad, soyad, parola, onay })
            }
            (_, _, p) => {
                hatalar.extend(p.err());
                Err(hatalar)
            }
        }
    }

    fn uye_ol(&self, ip: &str, mac: &str, form: &Form, d: Dil) -> Page {
        let dst = safe_dst(al(form, "dst"));
        let tel = Self::telefon_oku(form, d);
        let amac = self.kayit_oku(form, tel.as_deref().unwrap_or(""), d);
        match (tel, amac) {
            (Ok(tel), Ok(amac)) => {
                self.uye_kodu_iste(ip, mac, tel, amac, &dst, d, &|h| self.uye_ol_sayfasi(form, vec![("hata_genel", h)], &dst, d, false))
            }
            (tel, amac) => {
                let mut hatalar = amac.err().unwrap_or_default();
                hatalar.extend(tel.err());
                self.uye_ol_sayfasi(form, hatalar, &dst, d, false)
            }
        }
    }

    fn uye_giris(&self, ip: &str, mac: &str, form: &Form, d: Dil) -> Page {
        let dst = safe_dst(al(form, "dst"));
        let geri = |k: &'static str, ileti: String| self.uye_giris_sayfasi(form, vec![(k, ileti)], &dst, d);
        let tel = match Self::telefon_oku(form, d) {
            Ok(t) => t,
            Err((k, h)) => return geri(k, h),
        };
        let parola = al(form, "parola");
        if parola.is_empty() {
            return geri("hata_parola", dil::m(d, "parola_bos").into());
        }
        let sayac = format!("uye_hata:{mac}");
        let hatali = || {
            self.rl.hit(&sayac, (self.clock)());
            self.audit("UYE_PAROLA_HATALI", ip, mac, &tel, "");
            geri("hata_genel", dil::m(d, "uye_hatali").into())
        };
        let kilitli = |dk: i64| geri("hata_genel", dil::f(d, "uye_kilitli", &[&dk.to_string()]));
        if self.rl.count(&sayac, PAROLA_KILIT_SN, (self.clock)()) >= PAROLA_HATA_SINIRI {
            return kilitli((PAROLA_KILIT_SN / 60.0) as i64);
        }
        if parola.chars().count() > uye::PAROLA_EN_COK {
            return hatali(); // böyle bir parola olamaz; merkez 400 verirdi
        }
        match uye::giris(self.merkez().as_ref(), &*self.uye_http, &tel, &Parola::yeni(parola)) {
            Ok(GirisCevabi::Tamam) => self.uye_kodu_iste(ip, mac, tel.clone(), Amac::Giris, &dst, d, &|h| geri("hata_genel", h)),
            Ok(GirisCevabi::Hatali) => hatali(),
            Ok(GirisCevabi::Kilitli(dk)) => kilitli(dk),
            Err(e) => {
                eprintln!("üye girişi: {e}");
                geri("hata_genel", dil::m(d, "uyelik_ulasilamiyor").into())
            }
        }
    }

    /// Numara üye olsa da olmasa da kod gider: üyelik ancak kod doğrulanınca söylenir.
    fn parola_unuttum(&self, ip: &str, mac: &str, form: &Form, d: Dil) -> Page {
        let dst = safe_dst(al(form, "dst"));
        match Self::telefon_oku(form, d) {
            Ok(tel) => {
                self.uye_kodu_iste(ip, mac, tel, Amac::Yenileme, &dst, d, &|h| self.unuttum_sayfasi(form, vec![("hata_genel", h)], &dst, d))
            }
            Err(h) => self.unuttum_sayfasi(form, vec![h], &dst, d),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn uye_kodu_iste(&self, ip: &str, mac: &str, phone: String, amac: Amac, dst: &str, d: Dil, geri: &dyn Fn(String) -> Page) -> Page {
        self.uyelik_temizle();
        let (ad, soyad) = match &amac {
            Amac::Kayit { ad, soyad, .. } => (ad.clone(), soyad.clone()),
            _ => Default::default(),
        };
        self.kod_iste(ip, mac, KodIstegi { phone, ad, soyad, riza: true, dst: dst.to_string(), amac: Some(amac) }, d, geri)
    }

    /// Süresi geçen parolalar ve doğrulamalar bellekten atılır.
    pub(super) fn uyelik_temizle(&self) {
        let now = (self.clock)();
        lock(&self.pending).retain(|_, p| p.amac.is_none() || now < p.expires + BEKLEYEN_EK_SN);
        lock(&self.dogrulanmis).retain(|_, x| now < x.bitis);
    }

    // --- numara doğrulandıktan sonra
    /// Kod doğru: numara `DOGRULANMIS_SN` boyunca bu cihaz (MAC) için doğrulanmış sayılır. `pending` kilidi altında çağrılır ki
    /// aynı anda gelen ikinci istek arada "kod yok" görmesin.
    pub(super) fn dogrulandi(&self, mac: &str, p: &Pending, amac: Amac) -> Dogrulanmis {
        let isleniyor = !matches!(amac, Amac::Yenileme);
        let dg = Dogrulanmis { telefon: p.phone.clone(), amac, dst: p.dst.clone(), bitis: (self.clock)() + DOGRULANMIS_SN, isleniyor };
        lock(&self.dogrulanmis).insert(mac.into(), dg.clone());
        dg
    }

    fn dogrulanmis_oku(&self, mac: &str) -> Option<Dogrulanmis> {
        let now = (self.clock)();
        lock(&self.dogrulanmis).get(mac).filter(|x| now < x.bitis).cloned()
    }

    /// Bu cihazın doğrulanmış numarası varsa kaldığı adımın sayfası; istek sürüyorsa sonucu en çok 10 sn beklenir.
    pub fn devam(&self, ip: &str, mac: &str, d: Dil) -> Option<Page> {
        let mut dg = self.dogrulanmis_oku(mac)?;
        for _ in 0..50 {
            if !dg.isleniyor {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
            match self.dogrulanmis_oku(mac) {
                Some(x) => dg = x,
                None => return self.session_for(ip, mac).then(|| self.success_page(&dg.dst, d)),
            }
        }
        Some(match dg.amac {
            Amac::Yenileme => self.uye_sayfasi("yeni_parola", vec![], vec![], &dg.dst, d),
            Amac::Uyesiz => self.uye_ol_sayfasi(&Form::new(), vec![], &dg.dst, d, true),
            _ => self.tekrar_sayfasi("uyelik_ulasilamiyor", d),
        })
    }

    /// Doğrulanmış numara için merkez işini başlatır; `None`: doğrulama yok, süresi geçti ya da istek zaten sürüyor.
    fn basla(&self, mac: &str, amac: Option<Amac>) -> Option<Dogrulanmis> {
        let now = (self.clock)();
        let mut m = lock(&self.dogrulanmis);
        let dg = m.get_mut(mac).filter(|x| now < x.bitis && !x.isleniyor)?;
        dg.isleniyor = true;
        if let Some(a) = amac {
            dg.amac = a;
        }
        Some(dg.clone())
    }

    fn basla_ve_tamamla(&self, ip: &str, mac: &str, amac: Option<Amac>, d: Dil) -> Page {
        match self.basla(mac, amac) {
            Some(dg) => self.uyelik_tamamla(ip, mac, dg, d),
            None => self.devam(ip, mac, d).unwrap_or_else(|| self.kod_yok(d)),
        }
    }

    /// POST /uye-tamam: merkez kesikken kalan iş yeniden denenir.
    fn yeniden_dene(&self, ip: &str, mac: &str, d: Dil) -> Page {
        match self.dogrulanmis_oku(mac) {
            Some(x) if matches!(x.amac, Amac::Yenileme | Amac::Uyesiz) => {
                self.devam(ip, mac, d).unwrap_or_else(|| self.kod_yok(d))
            }
            Some(_) => self.basla_ve_tamamla(ip, mac, None, d),
            None if self.session_for(ip, mac) => self.success_page("", d), // çift dokunma: ilki bağladı
            None => self.kod_yok(d),
        }
    }

    /// POST /yeni-parola. Numara formdan okunmaz: yalnızca bu cihazın doğruladığı numaranın parolası değişir.
    fn yeni_parola(&self, ip: &str, mac: &str, form: &Form, d: Dil) -> Page {
        let Some(dg) = self.dogrulanmis_oku(mac).filter(|x| matches!(x.amac, Amac::Yenileme | Amac::YeniParola(_))) else {
            return self.yeniden_dene(ip, mac, d);
        };
        match Self::parola_oku(form, &dg.telefon, d) {
            Ok(p) => self.basla_ve_tamamla(ip, mac, Some(Amac::YeniParola(p)), d),
            Err(h) => self.uye_sayfasi("yeni_parola", vec![], vec![h], &dg.dst, d),
        }
    }

    /// POST /uye-ol-tamamla: üye olmadığı kod doğrulanınca anlaşılan numara, ikinci SMS olmadan üye olur.
    fn uyesiz_kayit(&self, ip: &str, mac: &str, form: &Form, d: Dil) -> Page {
        let Some(dg) = self.dogrulanmis_oku(mac).filter(|x| matches!(x.amac, Amac::Uyesiz)) else {
            return self.yeniden_dene(ip, mac, d);
        };
        match self.kayit_oku(form, &dg.telefon, d) {
            Ok(amac) => self.basla_ve_tamamla(ip, mac, Some(amac), d),
            Err(h) => self.uye_ol_sayfasi(form, h, &dg.dst, d, true),
        }
    }

    /// Doğrulanmış işi merkeze iletir ve dönen ad, soyadla oturumu açar.
    pub(super) fn uyelik_tamamla(&self, ip: &str, mac: &str, dg: Dogrulanmis, d: Dil) -> Page {
        let is = match &dg.amac {
            Amac::Kayit { ad, soyad, parola, onay } => uye::Is::Kayit { ad, soyad, parola, onay },
            Amac::Giris => uye::Is::Giris,
            Amac::YeniParola(p) => uye::Is::Parola(p),
            Amac::Yenileme | Amac::Uyesiz => return self.devam(ip, mac, d).unwrap_or_else(|| self.kod_yok(d)),
        };
        // istek bitti; `Some`: bundan sonraki adım
        let birak = |amac: Option<Amac>| {
            if let Some(x) = lock(&self.dogrulanmis).get_mut(mac) {
                x.isleniyor = false;
                if let Some(a) = amac {
                    x.amac = a;
                }
            }
        };
        let (tur, kisi) = match uye::tamam(self.merkez().as_ref(), &*self.uye_http, &dg.telefon, &is) {
            Ok(TamamCevabi::Yeni(k)) => ("yeni", k),
            Ok(TamamCevabi::Zaten(k)) => ("zaten", k),
            Ok(TamamCevabi::Tamam(k)) => (if matches!(dg.amac, Amac::Giris) { "giris" } else { "parola" }, k),
            Ok(TamamCevabi::Yok) => {
                birak(Some(Amac::Uyesiz));
                return self.uye_ol_sayfasi(&Form::new(), vec![], &dg.dst, d, true);
            }
            Err(e) => {
                eprintln!("üyelik: {e}");
                birak(None);
                return self.tekrar_sayfasi("uyelik_ulasilamiyor", d);
            }
        };
        let g = Giris { kisi: &dg.telefon, ad: &kisi.ad, soyad: &kisi.soyad, bitis: None, ek: "sozlesme=1 riza=1 giris=uye".into(), kod_id: None };
        let s = self.open_session(ip, mac, &g);
        let (olay, ek) = match tur {
            "giris" => ("UYE_GIRIS", String::new()),
            "parola" => ("UYE_PAROLA_YENI", String::new()),
            _ => ("UYE_KAYIT", format!("{tur} ")),
        };
        let oturum = s.as_ref().map_or("yok", |s| s.session_id.as_str());
        self.audit(olay, ip, mac, &dg.telefon, &format!("{ek}oturum={oturum}"));
        if s.is_none() {
            birak(Some(Amac::Giris)); // üyelik işi bitti; yeniden denemede yalnızca oturum açılır
            return self.tekrar_sayfasi("baglanti_acilamadi", d);
        }
        lock(&self.dogrulanmis).remove(mac);
        self.bitti_sayfasi(tur, &kisi.ad, &dg.dst, d)
    }

    fn bitti_sayfasi(&self, tur: &str, ad: &str, dst: &str, d: Dil) -> Page {
        let (baslik, metin) = match tur {
            "yeni" => (dil::m(d, "uye_yeni_baslik").to_string(), "uye_yeni_metin"),
            "zaten" => (dil::m(d, "uye_zaten_baslik").to_string(), "uye_zaten_metin"),
            "parola" => (dil::m(d, "uye_parola_baslik").to_string(), "uye_parola_metin"),
            _ => (dil::f(d, "uye_tekrar_baslik", &[ad]), "uye_tekrar_metin"),
        };
        // "zaten üyesiniz" okunmadan sayfa değişmesin (parola yenileme bağlantısı var): yönlendirme yok
        let (bas, not) = if tur == "zaten" {
            let adres = format!("{}/parola-unuttum?dil={}", html_escape(&self.taban()), d.kod());
            (String::new(), format!("<p>{} <a href=\"{adres}\">{}</a></p>", dil::m(d, "uye_zaten_parola"), dil::m(d, "parolami_unuttum")))
        } else {
            let hedef = html_escape(if dst.is_empty() { AFTER_LOGIN_URL } else { dst });
            (format!("<meta http-equiv=\"refresh\" content=\"3;url={hedef}\">"), String::new())
        };
        let sinif = if tur == "zaten" { "tamam" } else { "" };
        let ctx = vec![("baslik", baslik), ("metin", dil::m(d, metin).into()), ("sinif", sinif.into()), ("not_html", not), ("bas_html", bas)];
        self.uye_sayfasi("uye_bitti", ctx, vec![], "", d)
    }
}

#[cfg(test)]
mod testler;
