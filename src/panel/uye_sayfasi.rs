//! Üyeler (spec 2026-12-19): giriş sayfasından üye olanlar. Liste merkezden gelir, cihazda saklanmaz; telefon maskeli, silinecek
//! üye formda numarayla değil opak kimlikle taşınır. Gerekçe ve denetim kuralı Kullanıcılar sayfasındaki gibi.

use super::kayit_sayfalari::{kisi_bul, sir};
use super::misafir_sayfasi::OTURUM_HATA;
use super::*;
use crate::{kimlik, ulkeler, uye};

/// Sorgulu adres: `redirect` sorgusuz `/uyeler`'i Kayıtlar grubundaki düğmeye çevirir.
pub(super) const ILK_SAYFA: &str = "/uyeler?sayfa=1";
const ULASILAMIYOR: &str = "Üyelik hizmetine ulaşılamıyor. Birazdan yeniden deneyin.";

fn sayfa_no(m: &Form) -> i64 {
    m.get("sayfa").and_then(|s| s.parse().ok()).unwrap_or(1).clamp(1, 100_000)
}

impl Panel {
    pub(super) fn uyeler(&self, cfg: &Config, req: &Req, o: &Oturum) -> Resp {
        // arama kişisel veri içerir: yalnızca POST formdan (adrese girmez)
        let (ara, sayfa) = if req.method == "POST" {
            (req.form.get("ara").map_or("", |s| s.trim()).chars().take(60).collect::<String>(), sayfa_no(&req.form))
        } else {
            (String::new(), sayfa_no(&req.query))
        };
        if ara.is_empty() {
            self.audit(cfg, req, Some(o), "PANEL_UYELER", "");
        } else {
            self.audit(cfg, req, Some(o), "PANEL_UYE_ARA", &format!("ara={}", kimlik::denetim_metni(&ara)));
        }
        let merkez = crate::merkez::oku(&self.merkez_path);
        let (liste, toplam) = match uye::uyeler(merkez.as_ref(), &*self.http, &ara, sayfa) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("üyeler: {e}");
                return self.page(cfg, req, Some(o), "Üyeler", &format!("<div class=\"mesaj hata\">{ULASILAMIYOR}</div>"));
            }
        };
        let now = (self.clock)();
        let bagli: std::collections::HashSet<String> =
            ortak::load_sessions(&cfg.main.state_root).into_values().filter(|s| s.expires_epoch > now && !s.ip.is_empty()).map(|s| s.phone).collect();
        let sir = sir(cfg);
        let rows: Vec<Vec<String>> = liste
            .iter()
            .map(|u| {
                vec![
                    h(&format!("{} {}", u.ad, u.soyad)),
                    h(&ulkeler::mask_phone(&u.telefon)),
                    h(&ortak::tarih_goster(&u.olusturma)),
                    h(&ortak::tarih_saat_goster(&u.son_giris)),
                    if bagli.contains(&u.telefon) { "<span class=\"rozet bagli\">Bağlı</span>".into() } else { String::new() },
                    format!(
                        "<details class=\"yavas\"><summary class=\"dugme ikincil\">Sil</summary><form class=\"yavas-menu\" method=\"post\" action=\"/uyeler/sil\">\
                         {}<input type=\"hidden\" name=\"k\" value=\"{}\"><input type=\"hidden\" name=\"ara\" value=\"{}\"><input type=\"hidden\" name=\"sayfa\" value=\"{sayfa}\">\
                         <label class=\"secim\"><input type=\"checkbox\" name=\"onay\" value=\"1\" required> Üyeliğin silineceğini anladım</label><button>Üyeliği sil</button></form></details>",
                        csrf_input(o),
                        kimlik::opak(&sir, &u.telefon),
                        h(&ara)
                    ),
                ]
            })
            .collect();
        // sayfa geçişi de POST: aranan ad ya da numara adrese girmez
        let son = (toplam + uye::SAYFA_BOYU - 1) / uye::SAYFA_BOYU;
        let git = |ad: &str, n: i64| post_button(o, "/uyeler", ad, &[("ara", &ara), ("sayfa", &n.to_string())], "ikincil");
        let gecis = if son > 1 {
            format!(
                "<div class=\"eylemler\">{}<span class=\"not\">Sayfa {sayfa} / {son}</span>{}</div>",
                if sayfa > 1 { git("Önceki", sayfa - 1) } else { String::new() },
                if sayfa < son { git("Sonraki", sayfa + 1) } else { String::new() }
            )
        } else {
            String::new()
        };
        let body = format!(
            "<form class=\"satir kart\" method=\"post\" action=\"/uyeler\">{}<div><label for=\"ara\">Ad, soyad ya da telefon</label>\
             <input type=\"text\" id=\"ara\" name=\"ara\" maxlength=\"60\" value=\"{}\"></div><button>Ara</button></form>\
             <p class=\"not\">Bu sayfadaki her görüntüleme, arama ve silme kimin yaptığıyla birlikte kaydedilir ve hizmet sağlayıcı tarafından denetlenir.</p>\
             <p class=\"not\">Silince üyelik silinir, yasal internet kayıtları saklama süresi boyunca kalır. Silinen kişi yeniden üye olabilir; \
             gelmesini istemiyorsanız cihazını engelleyin.</p><p class=\"not\">{toplam} üye</p>{}{gecis}",
            csrf_input(o),
            h(&ara),
            table(&["Ad soyad", "Telefon", "Üyelik tarihi", "Son giriş", "", ""], &rows, if ara.is_empty() { "Henüz üye yok" } else { "Bu aramaya uyan üye yok" })
        );
        self.page(cfg, req, Some(o), "Üyeler", &body)
    }

    /// Önce merkezden silinir, sonra o numaranın bütün oturumları kapanır; 5651 dosyalarına dokunulmaz.
    pub(super) fn uye_sil(&self, cfg: &Config, req: &Req, o: &Oturum, now: f64) -> Resp {
        let don = |m: &str, hata: bool| redirect_ham(&format!("{ILK_SAYFA}&m={}{}", pct(m), if hata { "&e=1" } else { "" }));
        let al = |k: &str| req.form.get(k).map_or("", String::as_str);
        if al("onay") != "1" {
            return don("Onay işaretlenmedi; hiçbir üyelik silinmedi.", true);
        }
        let merkez = crate::merkez::oku(&self.merkez_path);
        let sir = sir(cfg);
        // opak kimlik → numara: önce bu cihazın kişi kayıtları, yoksa (cihaz değişmiş olabilir) düğmenin bulunduğu liste sayfası
        let k = al("k");
        let tel = kisi_bul(&cfg.main.log_root, &sir, k).map(Ok).or_else(|| {
            match uye::uyeler(merkez.as_ref(), &*self.http, al("ara"), sayfa_no(&req.form)) {
                Ok((l, _)) => l.into_iter().map(|u| u.telefon).find(|t| kimlik::opak(&sir, t) == k).map(Ok),
                Err(e) => Some(Err(e)),
            }
        });
        let silindi = match tel {
            None => return don("Üye bulunamadı; listeyi yenileyip yeniden deneyin.", true),
            Some(Err(e)) => Err(e),
            Some(Ok(t)) => uye::sil(merkez.as_ref(), &*self.http, &t).map(|vardi| (t, vardi)),
        };
        let (tel, vardi) = match silindi {
            Ok(v) => v,
            Err(e) => {
                eprintln!("üye silme: {e}");
                return don("Üyelik hizmetine ulaşılamıyor; üyelik silinmedi, bağlantılar açık.", true);
            }
        };
        let (kapanan, yazildi) = match ortak::state_lock(&cfg.main.state_root) {
            Ok(_g) => self.kimlik_oturumlari_kapat(cfg, &tel, "uye_silindi", now),
            Err(_) => (0, false),
        };
        self.audit(cfg, req, Some(o), "UYE_SIL", &format!("tel={tel} kapanan={kapanan}{}", if yazildi { "" } else { " hatali=1" }));
        if !yazildi {
            return don(&format!("Üyelik silindi; ama {OTURUM_HATA}"), true);
        }
        let ne = if vardi { "Üyelik silindi" } else { "Üyelik zaten silinmişti" };
        don(&if kapanan > 0 { format!("{ne}; {kapanan} cihazın bağlantısı kesildi.") } else { format!("{ne}.") }, false)
    }
}

/// `redirect` iletiyi `?m=` ile ekler; adreste zaten sorgu varken kullanılmaz.
fn redirect_ham(adres: &str) -> Resp {
    Resp { status: 303, body: String::new(), headers: vec![("Location".into(), adres.into())], file: None }
}

#[cfg(test)]
mod testler {
    use super::super::tests::*;
    use super::*;
    use crate::ortak::{Session, Sessions};
    use crate::uye::sahte::SahteMerkez;

    const NOW: f64 = 1_790_705_134.0;
    const AYSE: &str = "905334553132";
    const CAN: &str = "905321112233";

    fn kur() -> (Env, SahteMerkez) {
        let mut e = env();
        let s = SahteMerkez::default();
        s.ekle(AYSE, "Ayşe", "<b>Yılmaz", "ayse-parolasi");
        s.ekle(CAN, "Can", "Demir", "can-parolasi");
        e.p.http = s.http();
        (e, s)
    }

    fn oturumlar(e: &Env, kisiler: &[(&str, &str)]) -> String {
        let cfg = Config::load(&e.p.cfg_path).unwrap();
        let mut ses = Sessions::new();
        for (i, (mac, tel)) in kisiler.iter().enumerate() {
            ses.insert(mac.to_string(), Session { phone: tel.to_string(), ad: "A".into(), soyad: "B".into(), ip: format!("10.50.0.{}", 20 + i), session_id: format!("s{i}"),
                                                  start: ortak::now_iso(NOW - 60.0), start_epoch: NOW - 60.0, expires_epoch: NOW + 9999.0 });
        }
        std::fs::create_dir_all(&cfg.main.state_root).unwrap();
        ortak::save_sessions(&cfg.main.state_root, &ses).unwrap();
        cfg.main.state_root
    }

    fn opak(e: &Env, tel: &str) -> String {
        kimlik::opak(&sir(&Config::load(&e.p.cfg_path).unwrap()), tel)
    }

    fn denetim(e: &Env) -> String {
        std::fs::read_to_string(e.root.join("5651/gunluk/2026-09-29/denetim.csv")).unwrap_or_default()
    }

    #[test]
    fn uye_listesi() {
        let (e, _s) = kur();
        let (tok, csrf) = setup_and_login(&e, "mudur", "sahip-parola-12");
        // gerekçe olmadan ne liste ne merkez isteği
        let g = e.p.handle(&get("/uyeler", &[("sayfa", "1")], &tok)).body;
        assert!(g.contains("Gerekçe gerekli") && g.contains("value=\"/uyeler?sayfa=1\"") && !g.contains("Demir"));
        assert!(e.p.handle(&req("POST", "/uyeler", &[("csrf", &csrf), ("ara", "can")], Some(&tok))).body.contains("Gerekçe gerekli"));
        give_reason(&e, &tok, &csrf);
        oturumlar(&e, &[("aa:bb:cc:dd:ee:01", AYSE)]);
        // Kayıtlar sayfasında yalnızca düğme
        let grup = e.p.handle(&get("/kayitlar", &[], &tok)).body;
        assert!(grup.contains("id=\"uyeler\"") && grup.contains("href=\"/uyeler?sayfa=1\">Üyeleri göster") && !grup.contains("Demir"));
        let b = e.p.handle(&get("/uyeler", &[("sayfa", "1")], &tok)).body;
        assert!(b.contains("2 üye") && b.contains("Can Demir") && b.contains("+90 5XX XXX XX 32") && b.contains("01.09.2026") && b.contains("28.09.2026"), "{b}");
        assert!(b.contains("Ayşe &lt;b&gt;Yılmaz") && b.matches("rozet bagli").count() == 1);
        assert!(b.contains("yasal internet kayıtları saklama süresi boyunca kalır"));
        for gizli in [AYSE, "5334553132", CAN, "parolasi"] {
            assert!(!b.contains(gizli), "{gizli}");
        }
        let b = e.p.handle(&req("POST", "/uyeler", &[("csrf", &csrf), ("ara", "demir")], Some(&tok))).body;
        assert!(b.contains("1 üye") && !b.contains("Ayşe"));
        let a = denetim(&e);
        assert!(a.contains("PANEL_UYELER") && a.contains("PANEL_UYE_ARA") && a.contains("ara=demir gerekce="), "{a}");
    }

    #[test]
    fn uye_sil_onayli() {
        let (e, s) = kur();
        let (tok, csrf) = setup_and_login(&e, "mudur", "sahip-parola-12");
        give_reason(&e, &tok, &csrf);
        let state = oturumlar(&e, &[("aa:bb:cc:dd:ee:01", AYSE), ("aa:bb:cc:dd:ee:02", AYSE), ("aa:bb:cc:dd:ee:03", CAN)]);
        // geçmiş günün kaydı
        let eski = e.root.join(format!("5651/gunluk/2026-09-20/kullanicilar/{AYSE}.csv"));
        std::fs::create_dir_all(eski.parent().unwrap()).unwrap();
        std::fs::write(&eski, "zaman;olay;telefon\nx;OTURUM_BASLA;y\n").unwrap();
        let once = std::fs::read(&eski).unwrap();
        let k = opak(&e, AYSE);
        let gonder = |f: &[(&str, &str)]| e.p.handle(&req("POST", "/uyeler/sil", f, Some(&tok)));
        // onaysız, CSRF'siz, bilinmeyen kimlik: silinmez
        assert!(loc(&gonder(&[("csrf", &csrf), ("k", &k)])).contains("e=1"));
        assert_eq!(gonder(&[("k", &k), ("onay", "1")]).status, 403);
        assert!(loc(&gonder(&[("csrf", &csrf), ("k", "0123456789abcdef"), ("onay", "1")])).contains("e=1"));
        assert!(loc(&gonder(&[("csrf", &csrf), ("k", AYSE), ("onay", "1")])).contains("e=1"));
        assert_eq!((s.sayi("/api/uye-sil"), ortak::load_sessions(&state).len()), (0, 3));
        let r = gonder(&[("csrf", &csrf), ("k", &k), ("onay", "1")]);
        assert!(loc(&r).starts_with("/uyeler?sayfa=1&m=") && !loc(&r).contains("e=1"), "{}", loc(&r));
        assert_eq!(s.0.lock().unwrap().uyeler.keys().collect::<Vec<_>>(), [CAN]);
        assert_eq!(ortak::load_sessions(&state).keys().collect::<Vec<_>>(), ["aa:bb:cc:dd:ee:03"]);
        let oturum = std::fs::read_to_string(e.root.join("5651/gunluk/2026-09-29/oturum.csv")).unwrap();
        assert_eq!(oturum.matches("neden=uye_silindi").count(), 2, "{oturum}");
        assert_eq!(std::fs::read(&eski).unwrap(), once);
        let a = denetim(&e);
        assert!(a.contains(";UYE_SIL;") && a.contains(&format!("tel={AYSE} kapanan=2")), "{a}");
    }

    #[test]
    fn uye_merkez_hatasi() {
        let (e, s) = kur();
        let (tok, csrf) = setup_and_login(&e, "mudur", "sahip-parola-12");
        give_reason(&e, &tok, &csrf);
        let state = oturumlar(&e, &[("aa:bb:cc:dd:ee:01", AYSE)]);
        let k = opak(&e, AYSE);
        s.0.lock().unwrap().kapali = true;
        assert!(e.p.handle(&get("/uyeler", &[("sayfa", "1")], &tok)).body.contains("Üyelik hizmetine ulaşılamıyor"));
        let r = e.p.handle(&req("POST", "/uyeler/sil", &[("csrf", &csrf), ("k", &k), ("onay", "1")], Some(&tok)));
        assert!(loc(&r).contains("e=1") && ortak::load_sessions(&state).len() == 1);
        assert!(!denetim(&e).contains("UYE_SIL") && s.0.lock().unwrap().uyeler.len() == 2);
    }
}
