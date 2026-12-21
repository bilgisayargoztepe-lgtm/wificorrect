//! `uye` tablosu ve işlevleri (spec 2026-12-19). Numaralar uydurmadır.
use std::sync::{Arc, Barrier};

use super::*;
use crate::altin::Kayit as Altin;
use crate::test_yardim::{ortam, Ortam};

const NEDEN: &str = "üyelik: yeni özellik";
const TEL: &str = "905551112233";
const P: &str = "deneme-parola-1";

fn iki() -> (Ortam, i64, i64) {
    let o = ortam();
    let (a, _) = o.veri.musteri_ekle("", None).unwrap();
    let (b, _) = o.veri.musteri_ekle("", None).unwrap();
    (o, a, b)
}

fn kaydet(v: &Veri, m: i64, tel: &str, ad: &str, soyad: &str) -> Kayit {
    v.uye_kaydet(m, tel, ad, soyad, P, "onay").unwrap()
}

#[test]
fn isletmeye_ozel() {
    let _k = Altin::altinsiz(NEDEN);
    let (o, a, b) = iki();
    let v = &o.veri;
    assert_eq!(kaydet(v, a, TEL, "Ali", "Kaya"), Kayit::Yeni);
    assert!(v.uye_parola_dogru(a, TEL, P).unwrap() && !v.uye_parola_dogru(b, TEL, P).unwrap());
    assert!(v.uyeler(b, "", 1).unwrap().0.is_empty() && v.uye_giris(b, TEL).unwrap().is_none());
    assert_eq!(v.uye_kaydet(b, TEL, "Veli", "Ak", "baska-parola", "onay").unwrap(), Kayit::Yeni);
    assert!(!v.uye_parola_dogru(b, TEL, P).unwrap());
    assert!(v.uye_sil(a, TEL).unwrap() && !v.uye_sil(a, TEL).unwrap());
    assert_eq!((v.uye_sayisi(a).unwrap(), v.uye_sayisi(b).unwrap()), (0, 1));
    assert_eq!(v.uyeler(b, "", 1).unwrap().0[0].ad, "Veli");
}

#[test]
fn zaten_degistirmez() {
    let _k = Altin::altinsiz(NEDEN);
    let (o, a, _) = iki();
    let v = &o.veri;
    kaydet(v, a, TEL, "Ali", "Kaya");
    let Kayit::Zaten(u) = v.uye_kaydet(a, TEL, "Can", "Er", "ikinci-parola", "onay").unwrap() else { panic!("yeni üye oluştu") };
    assert_eq!((u.ad.as_str(), u.soyad.as_str()), ("Ali", "Kaya"));
    assert!(v.uye_parola_dogru(a, TEL, P).unwrap() && !v.uye_parola_dogru(a, TEL, "ikinci-parola").unwrap());
}

#[test]
fn ayni_anda_kayit() {
    let _k = Altin::altinsiz(NEDEN);
    let (o, a, _) = iki();
    let b = Arc::new(Barrier::new(2));
    let isler: Vec<_> = (0..2)
        .map(|_| {
            let (v, b) = (o.veri.clone(), b.clone());
            std::thread::spawn(move || {
                b.wait();
                v.uye_kaydet(a, TEL, "Ali", "Kaya", P, "onay").unwrap() == Kayit::Yeni
            })
        })
        .collect();
    let yeni = isler.into_iter().map(|t| t.join().unwrap()).filter(|y| *y).count();
    assert_eq!((yeni, o.veri.uye_sayisi(a).unwrap()), (1, 1));
}

#[test]
fn parola_ozeti() {
    let _k = Altin::altinsiz(NEDEN);
    let (o, a, _) = iki();
    kaydet(&o.veri, a, TEL, "Ali", "Kaya");
    kaydet(&o.veri, a, "905551112244", "Can", "Er");
    let ozetler: i64 = o.veri.kilit().query_row("SELECT COUNT(DISTINCT ozet) FROM uye", [], |r| r.get(0)).unwrap();
    assert_eq!(ozetler, 2);
    let ham = std::fs::read(o.dizin.join("m.db")).unwrap();
    assert!(!ham.windows(P.len()).any(|w| w == P.as_bytes()));
    for kotu in ["yedi777", &"x".repeat(129)] {
        assert!(matches!(o.veri.uye_kaydet(a, "905550000000", "A", "B", kotu, ""), Err(Hata::Deger(_))));
        assert!(matches!(o.veri.uye_parola_koy(a, TEL, kotu), Err(Hata::Deger(_))));
    }
    let uzun = "ğ".repeat(128);
    assert!(o.veri.uye_parola_koy(a, TEL, &uzun).unwrap().is_some());
    assert!(o.veri.uye_parola_dogru(a, TEL, &uzun).unwrap() && !o.veri.uye_parola_dogru(a, TEL, P).unwrap());
    assert!(o.veri.uye_parola_koy(a, "905550000000", P).unwrap().is_none());
}

#[test]
fn eskiler_silinir() {
    let _k = Altin::altinsiz(NEDEN);
    let (o, a, _) = iki();
    let v = &o.veri;
    kaydet(v, a, TEL, "Eski", "Uye");
    o.saat.ilerlet(2.0 * 86400.0);
    kaydet(v, a, "905551112244", "Yeni", "Uye");
    o.saat.ilerlet(729.0 * 86400.0); // ilki 731, ikincisi 729 gün
    assert_eq!(gunluk_temizlik(v).unwrap(), Some(1));
    assert_eq!(v.uyeler(a, "", 1).unwrap().0[0].ad, "Yeni");
    o.saat.ilerlet(300.0);
    assert_eq!(gunluk_temizlik(v).unwrap(), None); // günde bir
    v.uye_giris(a, "905551112244").unwrap();
    o.saat.ilerlet(86400.0 * 5.0);
    assert_eq!(gunluk_temizlik(v).unwrap(), Some(0)); // giriş süreyi yeniler
}

#[test]
fn arama() {
    let _k = Altin::altinsiz(NEDEN);
    let (o, a, _) = iki();
    let v = &o.veri;
    kaydet(v, a, "905551112233", "Çiğdem", "Işık");
    o.saat.ilerlet(1.0);
    kaydet(v, a, "905554445566", "Ali%", "İnce_");
    let bul = |s: &str| v.uyeler(a, s, 1).unwrap().0.into_iter().map(|u| u.ad).collect::<Vec<_>>();
    assert_eq!(bul(""), ["Ali%", "Çiğdem"]); // son giriş yeni önce
    assert_eq!((bul("çiğ"), bul("ÇİĞDEM IŞ"), bul("ışık")), (vec!["Çiğdem".to_string()], vec!["Çiğdem".into()], vec!["Çiğdem".into()]));
    assert_eq!((bul("%"), bul("_"), bul("ince")), (vec!["Ali%".to_string()], vec!["Ali%".into()], vec!["Ali%".into()]));
    assert_eq!((bul("0555 111"), bul("4445")), (vec!["Çiğdem".to_string()], vec!["Ali%".into()]));
    assert!(bul("yok").is_empty());
}

#[test]
fn sayfalar() {
    let _k = Altin::altinsiz(NEDEN);
    let (o, a, _) = iki();
    {
        // 51 üye doğrudan: parola özeti hesaplamak testi uzatırdı
        let c = o.veri.kilit();
        for i in 0..51 {
            c.execute(
                "INSERT INTO uye VALUES (?1, ?2, 'A', 'B', 't', 'o', 1, 'x', ?3, 'x', 'x')",
                params![a, format!("9055500000{i:02}"), format!("2026-01-01T00:00:{i:02}+03:00")],
            )
            .unwrap();
        }
    }
    let (ilk, toplam) = o.veri.uyeler(a, "", 1).unwrap();
    let (son, _) = o.veri.uyeler(a, "", 2).unwrap();
    assert_eq!((ilk.len(), toplam, son.len()), (50, 51, 1));
    assert_eq!((ilk[0].telefon.as_str(), son[0].telefon.as_str()), ("905550000050", "905550000000"));
    assert!(o.veri.uyeler(a, "", 3).unwrap().0.is_empty() && o.veri.uyeler(a, "", -4).unwrap().0.len() == 50);
}

#[test]
fn kilit_sayaci() {
    let k = ParolaKilidi::default();
    for i in 0..5 {
        assert!(k.dene(1, TEL, 1000.0 + i as f64).is_ok());
    }
    assert_eq!(k.dene(1, TEL, 1010.0), Err(15));
    assert!(k.dene(2, TEL, 1010.0).is_ok() && k.dene(1, "905550000000", 1010.0).is_ok());
    assert_eq!(k.dene(1, TEL, 1895.0), Err(1));
    assert!(k.dene(1, TEL, 1901.0).is_ok());
    k.ac(1, TEL);
    assert!((0..5).all(|_| k.dene(1, TEL, 1902.0).is_ok()));
}
