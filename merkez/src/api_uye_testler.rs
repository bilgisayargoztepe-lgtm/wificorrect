//! Üye uçları (spec 2026-12-19 "Uçlar"). Numaralar ve parolalar uydurmadır.
use serde_json::{json, Value};

use super::testler::{kur, post, post_ip, D, SSH, WG, WG2};
use crate::altin::Kayit;

const NEDEN: &str = "üyelik: yeni özellik";
const TEL: &str = "905551112233";
const P: &str = "deneme-parola-1";
const ONAY: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

struct U {
    d: D,
    /// (işletme, cihaz anahtarı)
    a: (i64, String),
    b: (i64, String),
}

fn hazirla() -> U {
    let d = kur(None);
    let bagla = |wg: &str| {
        let (n, _) = d.v.musteri_ekle("", None).unwrap();
        (n, d.v.cihaz_bagla(n, wg, SSH, "", "", "").unwrap().1)
    };
    let (a, b) = (bagla(WG), bagla(WG2));
    U { d, a, b }
}

fn iste(u: &U, k: &str, yol: &str, ek: Value) -> (u16, Value) {
    let mut g = json!({"cihaz_anahtari": k});
    for (x, y) in ek.as_object().unwrap() {
        g[x] = y.clone();
    }
    post(&u.d, yol, &g)
}

fn kayit(u: &U, k: &str, tel: &str, ad: &str) -> (u16, Value) {
    iste(u, k, "/api/uye-tamam", json!({"amac": "kayit", "telefon": tel, "ad": ad, "soyad": "Kaya", "parola": P, "onay_metin": ONAY}))
}

fn gir(u: &U, k: &str, tel: &str, parola: &str) -> Value {
    let (c, j) = iste(u, k, "/api/uye-giris", json!({"telefon": tel, "parola": parola}));
    assert_eq!(c, 200, "{j}");
    j
}

#[test]
fn akis() {
    let _k = Kayit::altinsiz(NEDEN);
    let u = hazirla();
    let k = &u.a.1;
    assert_eq!(kayit(&u, k, TEL, " Ali "), (200, json!({"sonuc": "yeni", "ad": "Ali", "soyad": "Kaya"})));
    assert_eq!(kayit(&u, k, TEL, "Can"), (200, json!({"sonuc": "zaten", "ad": "Ali", "soyad": "Kaya"})));
    assert_eq!(gir(&u, k, TEL, P), json!({"sonuc": "tamam"}));
    let tamam = json!({"sonuc": "tamam", "ad": "Ali", "soyad": "Kaya"});
    assert_eq!(iste(&u, k, "/api/uye-tamam", json!({"amac": "giris", "telefon": TEL})).1, tamam);
    assert_eq!(iste(&u, k, "/api/uye-tamam", json!({"amac": "parola", "telefon": TEL, "parola": "ikinci-parola"})).1, tamam);
    assert_eq!((gir(&u, k, TEL, P)["sonuc"].as_str(), gir(&u, k, TEL, "ikinci-parola")["sonuc"].as_str()), (Some("hatali"), Some("tamam")));
    let (_, l) = iste(&u, k, "/api/uyeler", json!({"ara": "ali", "sayfa": 1}));
    assert!(l["toplam"] == 1 && l["uyeler"][0]["telefon"] == TEL && l["uyeler"][0].as_object().unwrap().len() == 5, "{l}");
    assert_eq!(iste(&u, k, "/api/uye-sil", json!({"telefon": TEL})).1, json!({"sonuc": "silindi"}));
    assert_eq!(iste(&u, k, "/api/uye-sil", json!({"telefon": TEL})).1, json!({"sonuc": "yok"}));
    for g in [json!({"amac": "giris", "telefon": TEL}), json!({"amac": "parola", "telefon": TEL, "parola": P})] {
        assert_eq!(iste(&u, k, "/api/uye-tamam", g).1, json!({"sonuc": "yok"}));
    }
}

#[test]
fn giris_ayni_cevap() {
    let _k = Kayit::altinsiz(NEDEN);
    let u = hazirla();
    kayit(&u, &u.a.1, TEL, "Ali");
    assert_eq!(gir(&u, &u.a.1, TEL, "yanlis-parola"), json!({"sonuc": "hatali"}));
    assert_eq!(gir(&u, &u.a.1, "905559998877", "yanlis-parola"), json!({"sonuc": "hatali"}));
}

#[test]
fn kilit() {
    let _k = Kayit::altinsiz(NEDEN);
    let u = hazirla();
    let k = &u.a.1;
    kayit(&u, k, TEL, "Ali");
    kayit(&u, &u.b.1, TEL, "Ali");
    for tel in [TEL, "905559998877"] {
        for _ in 0..5 {
            assert_eq!(gir(&u, k, tel, "yanlis-parola")["sonuc"], "hatali");
        }
        assert_eq!(gir(&u, k, tel, P), json!({"sonuc": "kilitli", "dakika": 15}));
    }
    assert_eq!(gir(&u, &u.b.1, TEL, P)["sonuc"], "tamam"); // öteki işletme etkilenmez
    iste(&u, k, "/api/uye-tamam", json!({"amac": "parola", "telefon": TEL, "parola": P}));
    assert_eq!(gir(&u, k, TEL, P)["sonuc"], "tamam");
    assert_eq!(gir(&u, k, "905559998877", P)["sonuc"], "kilitli");
    u.d.saat.ilerlet(901.0);
    assert_eq!(gir(&u, k, "905559998877", P)["sonuc"], "hatali");
}

#[test]
fn baska_isletme() {
    let _k = Kayit::altinsiz(NEDEN);
    let u = hazirla();
    kayit(&u, &u.a.1, TEL, "Ali");
    let b = &u.b.1;
    let a_no = u.a.0;
    assert_eq!(iste(&u, b, "/api/uye-giris", json!({"telefon": TEL, "parola": P, "musteri": a_no})).1["sonuc"], "hatali");
    assert_eq!(iste(&u, b, "/api/uye-tamam", json!({"amac": "giris", "telefon": TEL, "musteri": a_no})).1["sonuc"], "yok");
    assert_eq!(iste(&u, b, "/api/uye-sil", json!({"telefon": TEL, "musteri": a_no})).1["sonuc"], "yok");
    assert_eq!(iste(&u, b, "/api/uyeler", json!({"musteri": a_no})).1["toplam"], 0);
    assert_eq!(u.d.v.uye_sayisi(a_no).unwrap(), 1);
}

#[test]
fn yetki() {
    let _k = Kayit::altinsiz(NEDEN);
    let u = hazirla();
    let uclar = [
        ("/api/uye-giris", json!({"telefon": TEL, "parola": P})),
        ("/api/uye-tamam", json!({"amac": "giris", "telefon": TEL})),
        ("/api/uyeler", json!({})),
        ("/api/uye-sil", json!({"telefon": TEL})),
    ];
    let hepsi = |k: &str, kod: u16| uclar.iter().all(|(y, g)| iste(&u, k, y, g.clone()).0 == kod);
    assert!(hepsi("bilinmeyen", 401) && hepsi(&u.a.1, 200));
    u.d.v.askiya_al(u.a.0, true).unwrap();
    assert!(hepsi(&u.a.1, 403));
    u.d.v.askiya_al(u.a.0, false).unwrap();
    u.d.v.serbest_birak(u.a.0, false).unwrap();
    assert!(uclar.iter().all(|(y, g)| iste(&u, &u.a.1, y, g.clone()).0 != 200));
}

#[test]
fn sinirlar() {
    let _k = Kayit::altinsiz(NEDEN);
    let u = hazirla();
    let k = &u.a.1;
    let taban = json!({"amac": "kayit", "telefon": TEL, "ad": "Ali", "soyad": "Kaya", "parola": P, "onay_metin": ONAY});
    let kotu = |alan: &str, v: Value| {
        let mut g = taban.clone();
        g[alan] = v;
        iste(&u, k, "/api/uye-tamam", g).0
    };
    for (alan, v) in [
        ("parola", json!("yedi777")),
        ("parola", json!("x".repeat(129))),
        ("ad", json!("  ")),
        ("ad", json!("x".repeat(41))),
        ("soyad", json!("a\nb")),
        ("telefon", json!("90555abc2233")),
        ("onay_metin", json!("onay")),
        ("amac", json!("baska")),
    ] {
        assert_eq!(kotu(alan, v.clone()), 400, "{alan} {v}");
    }
    assert_eq!(kotu("parola", json!("ğ".repeat(128))), 200);
    assert_eq!(iste(&u, k, "/api/uye-giris", json!({"telefon": TEL, "parola": "x".repeat(129)})).0, 400);
}

#[test]
fn hiz_siniri_cihaz_basina() {
    let _k = Kayit::altinsiz(NEDEN);
    let u = hazirla();
    let sor = |k: &str| iste(&u, k, "/api/uyeler", json!({})).0;
    assert!((0..60).all(|_| sor(&u.a.1) == 200)); // IP başına 20 sınırı kesmez
    assert_eq!((sor(&u.a.1), sor(&u.b.1)), (429, 200));
    u.d.saat.ilerlet(61.0);
    assert_eq!(sor(&u.a.1), 200);
    // bilinmeyen anahtar IP sınırında
    let bilinmeyen = || post_ip(&u.d, "/api/uyeler", &json!({"cihaz_anahtari": "x"}), "198.51.100.9").0;
    assert!((0..20).all(|_| bilinmeyen() == 401) && bilinmeyen() == 429);
}

#[test]
fn parola_sizmaz() {
    let _k = Kayit::altinsiz(NEDEN);
    let u = hazirla();
    let k = &u.a.1;
    let mut cevaplar = vec![kayit(&u, k, TEL, "Ali").1, gir(&u, k, TEL, P), gir(&u, k, TEL, "yanlis-parola")];
    cevaplar.push(iste(&u, k, "/api/uye-tamam", json!({"amac": "parola", "telefon": TEL, "parola": P})).1);
    cevaplar.push(iste(&u, k, "/api/uyeler", json!({})).1);
    let ozet: String = u.d.v.kilit().query_row("SELECT ozet FROM uye", [], |r| r.get(0)).unwrap();
    let hareket = u.d.v.hareketler(None, 300, None).unwrap().into_iter().map(|h| h.ayrinti).collect::<String>();
    let metin = format!("{cevaplar:?}{hareket}");
    assert!(!metin.contains(P) && !metin.contains(&ozet) && !metin.contains("tuz"));
}
