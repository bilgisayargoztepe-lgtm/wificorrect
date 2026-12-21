//! Plan 2026-12-19-misafir-uyeligi Task 4, 5, 6: portal üzerinden uçtan uca (sahte SMS, sahte merkez).

use super::super::tests::*;
use super::*;

const MAC2: &str = "aa:bb:cc:dd:ee:02";
const IP2: &str = "10.50.0.24";
const TEL: &str = "905334553132";
const PAROLA: &str = "mavi-kapı 42";

fn uyelik(tweak: impl FnOnce(&mut Config)) -> T {
    let t = setup(tweak);
    https_ac(&t);
    t
}

fn uye_form(ek: &[(&str, &str)]) -> Form {
    let mut f = form(&[
        ("ad", "Ali"),
        ("soyad", "Veli"),
        ("telefon", "0533 455 31 32"),
        ("parola", PAROLA),
        ("parola2", PAROLA),
        ("riza", "1"),
        ("sozlesme", "1"),
        ("dst", "http://neverssl.com/"),
    ]);
    f.extend(form(ek));
    f
}

fn gonder(t: &T, yol: &str, f: &Form) -> Page {
    t.p.uyelik_post(yol, IP, Some(MAC), f).unwrap()
}

fn giris_formu(tel: &str, parola: &str) -> Form {
    form(&[("telefon", tel), ("parola", parola)])
}

/// Gönderilen son kodla doğrular.
fn kodla(t: &T) -> Page {
    let kod = t.last_code();
    t.p.verify(IP, Some(MAC), &form(&[("kod", &kod)]))
}

fn oturum(t: &T, mac: &str) -> Option<Session> {
    ortak::load_sessions(&t.p.cfg.main.state_root).get(mac).cloned()
}

fn oturum_satirlari(t: &T) -> usize {
    t.read("5651/gunluk/2026-09-29/oturum.csv").matches("OTURUM_BASLA").count()
}

// ---------------------------------------------------------------- üye ol
#[test]
fn uye_ol_akisi() {
    let t = uyelik(|_| {});
    let pg = t.p.uyelik_get("/uye-ol", IP, Some(MAC), "http://neverssl.com/", Dil::Tr).unwrap();
    let html = t.p.render(&pg);
    assert!(html.contains("Üyeliğiniz yalnızca Bocafe&#x27;de geçerlidir.") && html.contains("autocomplete=\"new-password\""), "{html}");
    let pg = gonder(&t, "/uye-ol", &uye_form(&[]));
    assert_eq!((pg.tpl, t.sms_count(), t.uye.sayi("/api/uye-tamam")), ("kod", 1, 0));
    assert!(t.p.render(&pg).contains("Kodu girince üyeliğiniz açılır."));
    let pg = kodla(&t);
    assert_eq!((pg.tpl, pg.get("baslik")), ("uye_bitti", "Üyeliğiniz açıldı"));
    assert!(pg.get("bas_html").contains("url=http://neverssl.com/"));
    let g = t.uye.0.lock().unwrap().cagrilar.last().unwrap().1.clone();
    assert_eq!((g["amac"].as_str(), g["telefon"].as_str(), g["parola"].as_str()), (Some("kayit"), Some(TEL), Some(PAROLA)));
    assert_eq!(g["onay_metin"].as_str().unwrap().len(), 64);
    let s = oturum(&t, MAC).unwrap();
    assert_eq!((s.phone.as_str(), s.ip.as_str()), (TEL, IP));
    // 5651 kayıtları bugünkü biçimde
    let kisi = t.read(&format!("5651/gunluk/2026-09-29/kullanicilar/{TEL}.csv"));
    assert!(kisi.contains(&format!(";KAYIT;{TEL};Ali;Veli;{MAC};{IP};")) && kisi.contains(";OTURUM_BASLA;"), "{kisi}");
    assert!(t.read("5651/kullanicilar/index.csv").contains(&format!("{TEL};Ali;Veli;2026-09-29T21:05:34+03:00")));
    let a = t.audit_text();
    assert!(a.contains("OTP_BASARILI") && a.contains(";UYE_KAYIT;") && a.contains(&format!("yeni oturum={}", s.session_id)), "{a}");
    assert_eq!(t.p.home(IP, Some(MAC), "").tpl, "basarili");
}

#[test]
fn zaten_uye() {
    let t = uyelik(|_| {});
    t.uye.ekle(TEL, "Ayşe", "Yılmaz", "eski-parola");
    let pg = gonder(&t, "/uye-ol", &uye_form(&[]));
    assert!(pg.tpl == "kod" && !t.p.render(&pg).contains("zaten"), "üyelik koddan önce söylenmez");
    let pg = kodla(&t);
    assert_eq!((pg.tpl, pg.get("baslik")), ("uye_bitti", "Bu numarayla zaten üyesiniz"));
    let html = t.p.render(&pg);
    assert!(html.contains("/parola-unuttum?dil=tr") && !html.contains("http-equiv=\"refresh\""), "{html}");
    assert_eq!(t.uye.0.lock().unwrap().uyeler[TEL].2, "eski-parola");
    assert!(t.read("5651/kullanicilar/index.csv").contains(&format!("{TEL};Ayşe;Yılmaz;")));
    assert!(!t.read("5651/kullanicilar/index.csv").contains("Ali") && t.audit_text().contains("zaten oturum="));
}

#[test]
fn form_hatalari() {
    let t = uyelik(|_| {});
    for (alan, deger, hata) in [
        ("parola2", "başka-parola", "hata_parola2"),
        ("parola", "kısa", "hata_parola"),
        ("parola", "05334553132", "hata_parola"),
        ("riza", "", "hata_riza"),
        ("sozlesme", "", "hata_sozlesme"),
        ("ad", "1", "hata_ad"),
        ("telefon", "212", "hata_telefon"),
    ] {
        let pg = gonder(&t, "/uye-ol", &uye_form(&[(alan, deger)]));
        assert_eq!(pg.tpl, "uye_ol");
        assert!(!pg.get(hata).is_empty(), "{alan}={deger}");
        let html = t.p.render(&pg);
        assert!(html.contains("value=\"Veli\"") && !html.contains(PAROLA) && !html.contains(deger) || deger.len() < 4, "{alan}: {html}");
        if alan != "telefon" {
            assert!(html.contains("value=\"0533 455 31 32\""), "{alan}");
        }
    }
    assert_eq!((t.sms_count(), t.uye.0.lock().unwrap().cagrilar.len()), (0, 0));
}

#[test]
fn merkez_kesilirse() {
    let t = uyelik(|_| {});
    gonder(&t, "/uye-ol", &uye_form(&[]));
    t.uye.0.lock().unwrap().kapali = true;
    let pg = kodla(&t);
    assert_eq!(pg.tpl, "uye_tekrar");
    assert!(oturum(&t, MAC).is_none() && t.p.render(&pg).contains("action=\"https://"));
    assert_eq!(gonder(&t, "/uye-tamam", &Form::new()).tpl, "uye_tekrar"); // hâlâ kesik
    // dil değişince aynı adım
    assert_eq!(t.p.home_dil(IP, Some(MAC), "", Dil::En, true).tpl, "uye_tekrar");
    t.uye.0.lock().unwrap().kapali = false;
    let pg = gonder(&t, "/uye-tamam", &Form::new());
    assert_eq!((pg.tpl, pg.get("baslik"), t.sms_count()), ("uye_bitti", "Üyeliğiniz açıldı", 1));
    assert!(oturum(&t, MAC).is_some());

    // on dakika sonra doğrulama geçmez
    let t = uyelik(|_| {});
    gonder(&t, "/uye-ol", &uye_form(&[]));
    t.uye.0.lock().unwrap().kapali = true;
    kodla(&t);
    t.uye.0.lock().unwrap().kapali = false;
    t.advance(601.0);
    let pg = gonder(&t, "/uye-tamam", &Form::new());
    assert!(pg.tpl == "uye_giris" && pg.get("hata_genel").contains("Kod bulunamadı"));
    assert!(oturum(&t, MAC).is_none() && t.uye.0.lock().unwrap().uyeler.is_empty());
}

#[test]
fn cift_gonderim() {
    let t = uyelik(|_| {});
    gonder(&t, "/uye-ol", &uye_form(&[]));
    assert_eq!(kodla(&t).tpl, "uye_bitti");
    assert_eq!(kodla(&t).tpl, "basarili");
    assert_eq!(gonder(&t, "/uye-tamam", &Form::new()).tpl, "basarili");
    assert_eq!((oturum_satirlari(&t), t.uye.sayi("/api/uye-tamam")), (1, 1));
}

#[test]
fn ayni_anda_iki_dogrula() {
    // düğmeye iki kez basıldı: iki istek aynı anda; biri bağlar, öteki sonucunu bekler, merkeze tek istek gider
    let mut t = uyelik(|_| {});
    let ic = t.uye.http();
    t.p.uye_http = Box::new(move |y, g| {
        std::thread::sleep(std::time::Duration::from_millis(400));
        ic(y, g)
    });
    gonder(&t, "/uye-ol", &uye_form(&[]));
    let kod = form(&[("kod", &t.last_code())]);
    let sayfalar: Vec<&str> = std::thread::scope(|s| {
        let h: Vec<_> = (0..2).map(|_| s.spawn(|| t.p.verify(IP, Some(MAC), &kod).tpl)).collect();
        h.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert!(sayfalar.contains(&"uye_bitti") && sayfalar.contains(&"basarili"), "{sayfalar:?}");
    assert_eq!((oturum_satirlari(&t), t.uye.sayi("/api/uye-tamam")), (1, 1));
}

#[test]
fn uzun_form() {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let t = https_setup(&server);
    https_ac(&t);
    let parola = pct_encode(&"\u{1F600}\u{1F601}".repeat(64));
    let dst = pct_encode(&format!("http://a.com/?q={}", "ş".repeat(1000)));
    let govde = format!("ad=Ali&soyad=Veli&telefon=05334553132&riza=1&sozlesme=1&parola={parola}&parola2={parola}&dst={dst}");
    assert!(govde.len() > 4096);
    let c = http_istek_g(&t, &server, &post_istek("/uye-ol", HTTPS_AD, &govde), true);
    assert!(c.starts_with("HTTP/1.1 200") && t.sms_count() == 1, "{c}");
    // öteki formların sınırı değişmez
    let c = http_istek_g(&t, &server, &post_istek("/dogrula", HTTPS_AD, &govde), true);
    assert!(c.starts_with("HTTP/1.1 413"), "{c}");
}

#[test]
fn kipler() {
    let t = setup(|_| {});
    let isaret = t.root.join("state/uyelik-acildi");
    assert!(t.p.kip() == Kip::Eski && t.p.home(IP, Some(MAC), "").tpl == "giris" && !isaret.exists());
    assert!(t.p.uyelik_get("/uye-ol", IP, Some(MAC), "", Dil::Tr).is_none());
    assert!(t.p.uyelik_post("/uye-ol", IP, Some(MAC), &uye_form(&[])).is_none());
    https_ac(&t);
    assert!(t.p.kip() == Kip::Uyelik && isaret.exists());
    let html = t.p.render(&t.p.home(IP, Some(MAC), "http://a.com/?x=1&y=2"));
    assert!(html.contains("aria-current=\"page\">Üye girişi</a>") && html.contains("/uye-ol?dil=tr&amp;dst=http%3A%2F%2Fa.com%2F%3Fx%3D1%26y%3D2\">Üye ol</a>"), "{html}");
    // üyeliksiz SMS girişi kapalı
    assert_eq!(t.p.send_code(IP, Some(MAC), &good("5334553132")).tpl, "uye_giris");
    *t.p.https.write().unwrap() = None; // sertifika yok: portal yeniden başlamış gibi
    assert_eq!(t.p.kip(), Kip::Hazirlaniyor);
    for pg in [
        t.p.home(IP, Some(MAC), ""),
        t.p.send_code(IP, Some(MAC), &good("5334553132")),
        gonder(&t, "/uye-ol", &uye_form(&[])),
        gonder(&t, "/uye-giris", &giris_formu("5334553132", PAROLA)),
        t.p.uyelik_get("/parola-unuttum", IP, Some(MAC), "", Dil::Tr).unwrap(),
    ] {
        assert!(pg.tpl == "hata" && pg.get("mesaj").starts_with("Giriş hizmeti hazırlanıyor"), "{pg:?}");
    }
    assert_eq!((t.sms_count(), t.uye.0.lock().unwrap().cagrilar.len()), (0, 0));
}

#[test]
fn http_parola_islenmez() {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let t = https_setup(&server);
    https_ac(&t);
    let c = http_istek(&t, &server, &post_istek("/uye-ol", "{host}", "ad=Ali&soyad=Veli&telefon=05334553132&parola=gizli-parola&dil=en"));
    assert!(c.starts_with("HTTP/1.1 302") && konum(&c) == format!("https://{HTTPS_AD}/?dil=en") && !c.contains("gizli"), "{c}");
    assert_eq!((t.sms_count(), t.uye.0.lock().unwrap().cagrilar.len()), (0, 0));
    // üyelik yokken yollar ana sayfaya döner
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let t = https_setup(&server);
    for istek in [get_istek("/uye-ol", "{host}"), post_istek("/uye-giris", "{host}", "telefon=5334553132&parola=x")] {
        let c = http_istek(&t, &server, &istek);
        assert_eq!(konum(&c), format!("{}/", t.p.http_taban()));
    }
}

fn dosyalar(d: &Path, v: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        if e.path().is_dir() { dosyalar(&e.path(), v) } else { v.push(e.path()) }
    }
}

#[test]
fn parola_hicbir_yerde() {
    let t = uyelik(|_| {});
    gonder(&t, "/uye-ol", &uye_form(&[]));
    assert!(!format!("{:?}", lock(&t.p.pending)).contains(PAROLA));
    t.uye.0.lock().unwrap().kapali = true;
    let sayfa = t.p.render(&kodla(&t));
    assert!(!sayfa.contains(PAROLA) && !format!("{:?}", lock(&t.p.dogrulanmis)).contains(PAROLA));
    t.uye.0.lock().unwrap().kapali = false;
    gonder(&t, "/uye-tamam", &Form::new());
    assert!(lock(&t.p.dogrulanmis).is_empty() && lock(&t.p.pending).is_empty());
    let mut v = vec![];
    dosyalar(&t.root, &mut v);
    assert!(v.len() > 4);
    for f in v {
        let b = std::fs::read(&f).unwrap();
        assert!(!b.windows(PAROLA.len()).any(|w| w == PAROLA.as_bytes()), "{}", f.display());
    }
    // yarım kalan kayıt bellekte kalmaz
    t.advance(100.0);
    t.p.uyelik_post("/uye-ol", IP2, Some(MAC2), &uye_form(&[("telefon", "5321112233")])).unwrap();
    assert_eq!(lock(&t.p.pending).len(), 1);
    t.advance(t.p.cfg.limits.otp_ttl_sec as f64 + 601.0);
    t.p.uyelik_temizle();
    assert!(lock(&t.p.pending).is_empty());
}

#[test]
fn misafir_kodu_degismez() {
    let t = uyelik(|c| {
        c.main.isletme_turu = Some("otel".into());
        c.giris.misafir_kodu = true;
    });
    let html = t.p.render(&t.p.home(IP, Some(MAC), ""));
    assert!(html.contains(&format!("href=\"https://{HTTPS_AD}/misafir?dil=tr\">Otel misafiriyim</a>")), "{html}");
    assert_eq!(t.p.misafir_sayfasi(IP, Some(MAC), "", Dil::Tr).unwrap().tpl, "misafir");
    *t.p.https.write().unwrap() = None;
    assert!(t.p.render(&t.p.home(IP, Some(MAC), "")).contains("Otel misafiriyim"));
}

// ---------------------------------------------------------------- üye girişi
#[test]
fn giris_akisi() {
    let t = uyelik(|_| {});
    t.uye.ekle(TEL, "Ayşe", "Yılmaz", PAROLA);
    let html = t.p.render(&t.p.home(IP, Some(MAC), ""));
    assert!(!html.contains("name=\"riza\"") && !html.contains("name=\"sozlesme\"") && html.contains("autocomplete=\"current-password\""));
    let pg = gonder(&t, "/uye-giris", &giris_formu("5334553132", PAROLA));
    assert_eq!((pg.tpl, t.sms_count()), ("kod", 1));
    let pg = kodla(&t);
    assert_eq!((pg.tpl, pg.get("baslik")), ("uye_bitti", "Tekrar hoş geldiniz, Ayşe"));
    assert_eq!(oturum(&t, MAC).unwrap().phone, TEL);
    assert!(t.audit_text().contains(";UYE_GIRIS;"));
    // İngilizce sayfa
    let t = uyelik(|_| {});
    t.uye.ekle(TEL, "Ayşe", "Yılmaz", PAROLA);
    let mut f = giris_formu("5334553132", "yanlış-parola");
    f.insert("dil".into(), "en".into());
    assert_eq!(gonder(&t, "/uye-giris", &f).get("hata_genel"), "The number or password is incorrect.");
}

#[test]
fn yanlis_parola_sms_yok() {
    let t = uyelik(|_| {});
    t.uye.ekle(TEL, "Ayşe", "Yılmaz", PAROLA);
    let html = |f: &Form| t.p.render(&gonder(&t, "/uye-giris", f));
    let yanlis = html(&giris_formu("0533 455 31 32", "yanlış-parola"));
    assert!(yanlis.contains("Numara veya parola hatalı.") && yanlis.contains("value=\"0533 455 31 32\"") && !yanlis.contains("yanlış-parola"));
    assert_eq!(t.sms_count(), 0);
    assert!(t.audit_text().contains("UYE_PAROLA_HATALI"));
    // üye olmayan numara aynı cevabı alır
    let yok = html(&giris_formu("0532 111 22 33", "yanlış-parola"));
    assert_eq!(yok.replace("0532 111 22 33", "0533 455 31 32"), yanlis);
    // 128 karakterden uzun parola da aynı ileti (merkeze gitmez)
    let n = t.uye.sayi("/api/uye-giris");
    assert!(html(&giris_formu("0533 455 31 32", &"x".repeat(129))).contains("Numara veya parola hatalı."));
    assert_eq!(t.uye.sayi("/api/uye-giris"), n);
}

#[test]
fn telefon_yazimlari() {
    let t = uyelik(|_| {});
    for tel in ["0533 455 31 32", "5334553132", "+90 533 455 31 32", "905334553132"] {
        gonder(&t, "/uye-giris", &giris_formu(tel, "x"));
    }
    let d = t.uye.0.lock().unwrap();
    assert!(d.cagrilar.len() == 4 && d.cagrilar.iter().all(|(_, g)| g["telefon"] == TEL), "{:?}", d.cagrilar.len());
}

#[test]
fn kilitli() {
    let t = uyelik(|_| {});
    t.uye.0.lock().unwrap().kilit = Some(12);
    let html = t.p.render(&gonder(&t, "/uye-giris", &giris_formu("5334553132", PAROLA)));
    assert!(html.contains("12 dakika sonra") && html.contains("Parolamı unuttum"), "{html}");
    // cihaz başına 10 yanlış: 11. deneme merkeze gitmez, doğru parola da
    let t = uyelik(|_| {});
    t.uye.ekle(TEL, "Ayşe", "Yılmaz", PAROLA);
    for i in 0..10 {
        gonder(&t, "/uye-giris", &giris_formu(&format!("53211122{i:02}"), "yanlış"));
    }
    assert!(gonder(&t, "/uye-giris", &giris_formu("5334553132", PAROLA)).get("hata_genel").contains("15 dakika sonra"));
    assert_eq!((t.uye.sayi("/api/uye-giris"), t.sms_count()), (10, 0));
    assert_eq!(t.p.uyelik_post("/uye-giris", IP2, Some(MAC2), &giris_formu("5334553132", PAROLA)).unwrap().tpl, "kod"); // başka cihaz etkilenmez
    t.advance(901.0);
    assert_eq!(gonder(&t, "/uye-giris", &giris_formu("5334553132", PAROLA)).tpl, "kod");
}

#[test]
fn arada_silindi() {
    let t = uyelik(|_| {});
    t.uye.ekle(TEL, "Ayşe", "Yılmaz", PAROLA);
    gonder(&t, "/uye-giris", &giris_formu("5334553132", PAROLA));
    t.uye.0.lock().unwrap().uyeler.clear(); // panelden silindi
    let pg = kodla(&t);
    assert_eq!((pg.tpl, pg.get("baslik")), ("uye_tamamla", "Bu numarayla üyelik bulunamadı"));
    assert!(oturum(&t, MAC).is_none() && !t.p.render(&pg).contains("name=\"telefon\""));
}

#[test]
fn iki_cihaz_tek_uye() {
    let t = uyelik(|c| c.main.max_devices_per_phone = 2);
    t.uye.ekle(TEL, "Ayşe", "Yılmaz", PAROLA);
    for (i, mac) in ["aa:bb:cc:dd:ee:01", "aa:bb:cc:dd:ee:02", "aa:bb:cc:dd:ee:03"].into_iter().enumerate() {
        let ip = format!("10.50.0.{}", 30 + i);
        assert_eq!(t.p.uyelik_post("/uye-giris", &ip, Some(mac), &giris_formu("5334553132", PAROLA)).unwrap().tpl, "kod");
        let kod = t.last_code();
        assert_eq!(t.p.verify(&ip, Some(mac), &form(&[("kod", &kod)])).tpl, "uye_bitti");
        t.advance(61.0);
        if i == 1 {
            assert!(oturum(&t, "aa:bb:cc:dd:ee:01").is_some() && oturum(&t, "aa:bb:cc:dd:ee:02").is_some());
        }
    }
    assert!(oturum(&t, "aa:bb:cc:dd:ee:01").is_none() && oturum(&t, "aa:bb:cc:dd:ee:03").is_some());
    assert_eq!(t.read("5651/kullanicilar/index.csv").matches(TEL).count(), 1);
    assert_eq!(t.uye.0.lock().unwrap().uyeler.len(), 1);
}

#[test]
fn tekrar_gonder() {
    let t = uyelik(|_| {});
    t.uye.ekle(TEL, "Ayşe", "Yılmaz", PAROLA);
    gonder(&t, "/uye-giris", &giris_formu("5334553132", PAROLA));
    assert!(t.p.resend(IP, Some(MAC)).get("not").starts_with("Kod az önce gönderildi"));
    t.advance(61.0);
    assert_eq!(t.p.resend(IP, Some(MAC)).tpl, "kod");
    assert_eq!((t.sms_count(), t.uye.sayi("/api/uye-giris")), (2, 1));
    assert_eq!(kodla(&t).get("baslik"), "Tekrar hoş geldiniz, Ayşe");
}

#[test]
fn merkez_yok() {
    let t = uyelik(|_| {});
    t.uye.ekle(TEL, "Ayşe", "Yılmaz", PAROLA);
    t.uye.0.lock().unwrap().kapali = true;
    for _ in 0..12 {
        assert!(gonder(&t, "/uye-giris", &giris_formu("5334553132", PAROLA)).get("hata_genel").starts_with("Üyelik hizmetine şu an ulaşılamıyor"));
    }
    t.uye.0.lock().unwrap().kapali = false;
    assert_eq!(gonder(&t, "/uye-giris", &giris_formu("5334553132", PAROLA)).tpl, "kod"); // deneme sayılmadı
}

// ---------------------------------------------------------------- parolamı unuttum
#[test]
fn yenileme() {
    let t = uyelik(|_| {});
    t.uye.ekle(TEL, "Ayşe", "Yılmaz", "eski-parola");
    assert_eq!(gonder(&t, "/parola-unuttum", &form(&[("telefon", "5334553132")])).tpl, "kod");
    let pg = kodla(&t);
    assert_eq!(pg.tpl, "yeni_parola");
    assert!(oturum(&t, MAC).is_none() && t.uye.sayi("/api/uye-tamam") == 0);
    assert_eq!(kodla(&t).tpl, "yeni_parola"); // sayfa yenilendi
    let pg = gonder(&t, "/yeni-parola", &form(&[("parola", PAROLA), ("parola2", PAROLA)]));
    assert_eq!((pg.tpl, pg.get("baslik"), t.sms_count()), ("uye_bitti", "Parolanız yenilendi", 1));
    assert_eq!(t.uye.0.lock().unwrap().uyeler[TEL].2, PAROLA);
    assert!(oturum(&t, MAC).is_some() && t.audit_text().contains(";UYE_PAROLA_YENI;"));
}

#[test]
fn kodsuz_yenileme_yok() {
    let t = uyelik(|_| {});
    t.uye.ekle(TEL, "Ayşe", "Yılmaz", "eski-parola");
    let yeni = form(&[("telefon", "5334553132"), ("parola", PAROLA), ("parola2", PAROLA)]);
    assert!(gonder(&t, "/yeni-parola", &yeni).get("hata_genel").contains("Kod bulunamadı"));
    // kod istendi ama girilmedi
    gonder(&t, "/parola-unuttum", &form(&[("telefon", "5334553132")]));
    assert_ne!(gonder(&t, "/yeni-parola", &yeni).tpl, "uye_bitti");
    // başka numarayı doğrulayan, formdaki numarayla başkasının parolasını değiştiremez
    t.advance(61.0);
    t.uye.ekle("905321112233", "Can", "Demir", "can-parola");
    gonder(&t, "/parola-unuttum", &form(&[("telefon", "5321112233")]));
    assert_eq!(kodla(&t).tpl, "yeni_parola");
    // doğrulama yalnızca o cihazın
    let baska = t.p.uyelik_post("/yeni-parola", IP2, Some(MAC2), &yeni).unwrap();
    assert!(baska.get("hata_genel").contains("Kod bulunamadı"));
    assert_eq!(t.uye.sayi("/api/uye-tamam"), 0);
    gonder(&t, "/yeni-parola", &yeni);
    let d = t.uye.0.lock().unwrap();
    assert_eq!((d.uyeler[TEL].2.as_str(), d.uyeler["905321112233"].2.as_str()), ("eski-parola", PAROLA));
}

#[test]
fn uye_degilse() {
    let t = uyelik(|_| {});
    gonder(&t, "/parola-unuttum", &form(&[("telefon", "5334553132")]));
    kodla(&t);
    let pg = gonder(&t, "/yeni-parola", &form(&[("parola", PAROLA), ("parola2", PAROLA)]));
    assert_eq!((pg.tpl, pg.get("baslik")), ("uye_tamamla", "Bu numarayla üyelik bulunamadı"));
    // eksik form: doğrulama harcanmaz; formdaki başka numara yok sayılır
    assert_eq!(gonder(&t, "/uye-ol-tamamla", &uye_form(&[("riza", "")])).tpl, "uye_tamamla");
    let pg = gonder(&t, "/uye-ol-tamamla", &uye_form(&[("telefon", "5321112233")]));
    assert_eq!((pg.tpl, pg.get("baslik"), t.sms_count()), ("uye_bitti", "Üyeliğiniz açıldı", 1));
    assert_eq!(t.uye.0.lock().unwrap().uyeler.keys().collect::<Vec<_>>(), [TEL]);
}

#[test]
fn kodtan_once_sizmaz() {
    let t = uyelik(|_| {});
    t.uye.ekle(TEL, "Ayşe", "Yılmaz", PAROLA);
    let sayfa = |mac: &str, ip: &str, tel: &str| t.p.render(&t.p.uyelik_post("/parola-unuttum", ip, Some(mac), &form(&[("telefon", tel)])).unwrap());
    assert_eq!(sayfa(MAC, IP, "5334553132"), sayfa(MAC2, IP2, "5321112232")); // maskede son iki hane aynı
    assert_eq!(t.uye.0.lock().unwrap().cagrilar.len(), 0);
}

#[test]
fn zayif_parola() {
    let t = uyelik(|_| {});
    t.uye.ekle(TEL, "Ayşe", "Yılmaz", "eski-parola");
    gonder(&t, "/parola-unuttum", &form(&[("telefon", "5334553132")]));
    kodla(&t);
    for (a, b) in [("12345678", "12345678"), ("05334553132", "05334553132"), (PAROLA, "başka")] {
        let pg = gonder(&t, "/yeni-parola", &form(&[("parola", a), ("parola2", b)]));
        assert!(pg.tpl == "yeni_parola" && !(pg.get("hata_parola").is_empty() && pg.get("hata_parola2").is_empty()), "{a}");
    }
    assert_eq!(t.uye.sayi("/api/uye-tamam"), 0);
    assert_eq!(gonder(&t, "/yeni-parola", &form(&[("parola", PAROLA), ("parola2", PAROLA)])).tpl, "uye_bitti");
}

#[test]
fn akis_degisirse_son_istek_gecerli() {
    // parolamı unuttum → vazgeçip aynı numarayla üye ol (60 sn içinde): yeni SMS gitmez, gelen kod üyeliği açar
    let t = uyelik(|_| {});
    gonder(&t, "/parola-unuttum", &form(&[("telefon", "5334553132")]));
    assert_eq!(gonder(&t, "/uye-ol", &uye_form(&[])).tpl, "kod");
    assert_eq!(t.sms_count(), 1);
    assert_eq!(kodla(&t).get("baslik"), "Üyeliğiniz açıldı");
}

#[test]
fn oturum_acilamazsa_yeniden_denenir() {
    // nft başarısız (.99): üyelik açıldı, yeniden denemede ikinci kayıt gitmez
    let t = uyelik(|_| {});
    let ip = "10.50.0.99";
    t.p.uyelik_post("/uye-ol", ip, Some(MAC), &uye_form(&[])).unwrap();
    let kod = t.last_code();
    let pg = t.p.verify(ip, Some(MAC), &form(&[("kod", &kod)]));
    assert_eq!((pg.tpl, pg.get("hata_genel")), ("uye_tekrar", "Bağlantı açılamadı, lütfen tekrar deneyin."));
    let pg = gonder(&t, "/uye-tamam", &Form::new()); // yeni IP ile
    assert_eq!((pg.tpl, pg.get("baslik")), ("uye_bitti", "Tekrar hoş geldiniz, Ali"));
    assert!(oturum(&t, MAC).is_some());
}
