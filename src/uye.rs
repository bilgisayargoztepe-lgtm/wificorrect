//! Misafir üyeliği (spec 2026-12-19): merkez istemcisi ve parola kuralı. Üyeler merkezde durur; cihaz parolayı yalnızca bellekte
//! tutar ve merkeze aynen iletir. Hata metinlerinde parola, numara ve cihaz anahtarı geçmez.

use crate::merkez::{Http, Merkez};
use serde_json::{json, Value};

pub const PAROLA_EN_AZ: usize = 8;
pub const PAROLA_EN_COK: usize = 128;

/// Üyenin parolası: `{:?}` ile yazılamaz.
#[derive(Clone, PartialEq)]
pub struct Parola(String);

impl Parola {
    pub fn yeni(s: &str) -> Parola {
        Parola(s.to_string())
    }
}

impl std::fmt::Debug for Parola {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("***")
    }
}

/// Çok kolay parolalar (küçük harfle karşılaştırılır; tek karakterin tekrarı ve kişinin numarası ayrıca denetlenir).
const YASAKLI: [&str; 20] = [
    "12345678", "123456789", "1234567890", "01234567", "0123456789", "87654321", "987654321", "11223344", "12341234", "password", "password1",
    "qwertyui", "qwerty123", "asdfghjk", "abcdefgh", "abcd1234", "1q2w3e4r", "sifre123", "sifre1234", "parola123",
];

/// Parola kabul edilmezse nedeni (dil anahtarı). `tel`: kişinin numarası (`905…`); kendi numarası parola olamaz.
pub fn parola_sorunu(parola: &str, tel: &str) -> Option<&'static str> {
    let n = parola.chars().count();
    if n < PAROLA_EN_AZ {
        return Some("parola_kisa");
    }
    if n > PAROLA_EN_COK {
        return Some("parola_uzun");
    }
    let ilk = parola.chars().next();
    let kucuk = parola.trim().to_lowercase();
    // yalnızca rakam ve numara ayraçlarından oluşuyorsa kişinin numarasının sonu mu (0533…, 533…, +90 533…)
    let sade: String = parola.chars().filter(|c| !matches!(c, ' ' | '+' | '-' | '(' | ')')).collect();
    let numara = sade.bytes().all(|b| b.is_ascii_digit()) && {
        let s = sade.trim_start_matches('0');
        s.len() >= 7 && tel.ends_with(s)
    };
    (parola.chars().all(|c| Some(c) == ilk) || YASAKLI.contains(&kucuk.as_str()) || numara).then_some("parola_kolay")
}

#[derive(Debug, PartialEq)]
pub enum GirisCevabi {
    Tamam,
    Hatali,
    /// kalan dakika
    Kilitli(i64),
}

/// Numara doğrulandıktan sonra merkezden istenen iş.
pub enum Is<'a> {
    Kayit { ad: &'a str, soyad: &'a str, parola: &'a Parola, onay: &'a str },
    Giris,
    Parola(&'a Parola),
}

/// Merkezdeki üyelik kaydının adı ve soyadı (oturum kaydına bunlar girer).
#[derive(Debug, PartialEq)]
pub struct Kisi {
    pub ad: String,
    pub soyad: String,
}

#[derive(Debug, PartialEq)]
pub enum TamamCevabi {
    Yeni(Kisi),
    Zaten(Kisi),
    Tamam(Kisi),
    Yok,
}

fn cagir(m: Option<&Merkez>, http: &Http, yol: &str, mut govde: Value) -> Result<(String, Value), String> {
    let m = m.ok_or("merkeze bağlı değil")?;
    govde["cihaz_anahtari"] = json!(m.cihaz_anahtari);
    let (d, v) = crate::merkez::cagir(http, yol, &govde)?;
    if d != 200 {
        return Err(format!("merkez üyelik: HTTP {d}"));
    }
    let sonuc = v.get("sonuc").and_then(Value::as_str).unwrap_or("").to_string();
    Ok((sonuc, v))
}

fn bozuk<T>() -> Result<T, String> {
    Err("merkez üyelik: geçersiz yanıt".into())
}

fn metin(v: &Value, alan: &str) -> Option<String> {
    v.get(alan).and_then(Value::as_str).map(str::to_string)
}

/// Parola denetimi. Yanlış parola ile üye olmayan numara aynı cevabı alır.
pub fn giris(m: Option<&Merkez>, http: &Http, tel: &str, parola: &Parola) -> Result<GirisCevabi, String> {
    let (s, v) = cagir(m, http, "/api/uye-giris", json!({"telefon": tel, "parola": parola.0}))?;
    match s.as_str() {
        "tamam" => Ok(GirisCevabi::Tamam),
        "hatali" => Ok(GirisCevabi::Hatali),
        "kilitli" => Ok(GirisCevabi::Kilitli(v.get("dakika").and_then(Value::as_i64).unwrap_or(15).clamp(1, 60))),
        _ => bozuk(),
    }
}

/// Yalnızca numara SMS koduyla doğrulandıktan sonra çağrılır.
pub fn tamam(m: Option<&Merkez>, http: &Http, tel: &str, is: &Is) -> Result<TamamCevabi, String> {
    let govde = match is {
        Is::Kayit { ad, soyad, parola, onay } => {
            json!({"amac": "kayit", "telefon": tel, "ad": ad, "soyad": soyad, "parola": parola.0, "onay_metin": onay})
        }
        Is::Giris => json!({"amac": "giris", "telefon": tel}),
        Is::Parola(p) => json!({"amac": "parola", "telefon": tel, "parola": p.0}),
    };
    let (s, v) = cagir(m, http, "/api/uye-tamam", govde)?;
    if s == "yok" {
        return Ok(TamamCevabi::Yok);
    }
    let (Some(ad), Some(soyad)) = (metin(&v, "ad"), metin(&v, "soyad")) else { return bozuk() };
    let k = Kisi { ad, soyad };
    match s.as_str() {
        "yeni" => Ok(TamamCevabi::Yeni(k)),
        "zaten" => Ok(TamamCevabi::Zaten(k)),
        "tamam" => Ok(TamamCevabi::Tamam(k)),
        _ => bozuk(),
    }
}

/// İşletme panelindeki liste satırı.
#[derive(Debug, Clone, PartialEq)]
pub struct Uye {
    pub telefon: String,
    pub ad: String,
    pub soyad: String,
    pub olusturma: String,
    pub son_giris: String,
}

/// Merkezin sayfa başına verdiği üye sayısı.
pub const SAYFA_BOYU: i64 = 50;

/// Son giriş yeni önce; `sayfa` 1'den başlar. Dönen sayı aramaya uyanların toplamı.
pub fn uyeler(m: Option<&Merkez>, http: &Http, ara: &str, sayfa: i64) -> Result<(Vec<Uye>, i64), String> {
    let (s, v) = cagir(m, http, "/api/uyeler", json!({"ara": ara, "sayfa": sayfa}))?;
    let (Some(l), Some(toplam), "tamam") = (v.get("uyeler").and_then(Value::as_array), v.get("toplam").and_then(Value::as_i64), s.as_str()) else {
        return bozuk();
    };
    let uye = |u: &Value| {
        Some(Uye {
            telefon: metin(u, "telefon")?,
            ad: metin(u, "ad")?,
            soyad: metin(u, "soyad")?,
            olusturma: metin(u, "olusturma")?,
            son_giris: metin(u, "son_giris")?,
        })
    };
    l.iter().map(uye).collect::<Option<Vec<_>>>().map_or_else(bozuk, |l| Ok((l, toplam)))
}

/// `false`: böyle bir üye yok (zaten silinmiş).
pub fn sil(m: Option<&Merkez>, http: &Http, tel: &str) -> Result<bool, String> {
    match cagir(m, http, "/api/uye-sil", json!({"telefon": tel}))?.0.as_str() {
        "silindi" => Ok(true),
        "yok" => Ok(false),
        _ => bozuk(),
    }
}

/// Testler için üyeleri bellekte tutan sahte merkez (`merkez/src/api.rs` üye uçlarının cevapları).
#[cfg(test)]
pub mod sahte {
    use super::*;
    use std::collections::BTreeMap;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    pub struct Durum {
        /// telefon → (ad, soyad, parola)
        pub uyeler: BTreeMap<String, (String, String, String)>,
        pub kapali: bool,
        /// `uye-giris` bu kadar dakika kilitli
        pub kilit: Option<i64>,
        /// (yol, gövde)
        pub cagrilar: Vec<(String, Value)>,
    }

    #[derive(Clone, Default)]
    pub struct SahteMerkez(pub Arc<Mutex<Durum>>);

    fn kisi(sonuc: &str, u: Option<&(String, String, String)>) -> Value {
        u.map_or(json!({"sonuc": "yok"}), |u| json!({"sonuc": sonuc, "ad": u.0, "soyad": u.1}))
    }

    impl SahteMerkez {
        pub fn http(&self) -> Box<Http> {
            let d = self.0.clone();
            Box::new(move |yol, govde| {
                let mut d = d.lock().unwrap();
                let g: Value = serde_json::from_str(govde).unwrap();
                d.cagrilar.push((yol.to_string(), g.clone()));
                if d.kapali {
                    return Err("merkeze ulaşılamadı".into());
                }
                let al = |k: &str| g[k].as_str().unwrap_or("").to_string();
                let tel = al("telefon");
                let c = match (yol, al("amac").as_str()) {
                    ("/api/uye-giris", _) => match d.kilit {
                        Some(dk) => json!({"sonuc": "kilitli", "dakika": dk}),
                        None if d.uyeler.get(&tel).is_some_and(|u| u.2 == al("parola")) => json!({"sonuc": "tamam"}),
                        None => json!({"sonuc": "hatali"}),
                    },
                    ("/api/uye-tamam", "kayit") if d.uyeler.contains_key(&tel) => kisi("zaten", d.uyeler.get(&tel)),
                    ("/api/uye-tamam", "kayit") => {
                        d.uyeler.insert(tel.clone(), (al("ad"), al("soyad"), al("parola")));
                        kisi("yeni", d.uyeler.get(&tel))
                    }
                    ("/api/uye-tamam", "giris") => kisi("tamam", d.uyeler.get(&tel)),
                    ("/api/uye-tamam", "parola") => {
                        if let Some(u) = d.uyeler.get_mut(&tel) {
                            u.2 = al("parola");
                        }
                        kisi("tamam", d.uyeler.get(&tel))
                    }
                    ("/api/uyeler", _) => {
                        let ara = al("ara").to_lowercase();
                        let l: Vec<Value> = d
                            .uyeler
                            .iter()
                            .filter(|(t, u)| t.contains(&ara) || format!("{} {}", u.0, u.1).to_lowercase().contains(&ara))
                            .map(|(t, u)| {
                                json!({"telefon": t, "ad": u.0, "soyad": u.1, "olusturma": "2026-09-01T10:00:00+03:00", "son_giris": "2026-09-28T11:30:00+03:00"})
                            })
                            .collect();
                        json!({"sonuc": "tamam", "toplam": l.len(), "uyeler": l})
                    }
                    ("/api/uye-sil", _) => json!({"sonuc": if d.uyeler.remove(&tel).is_some() { "silindi" } else { "yok" }}),
                    _ => panic!("beklenmeyen istek {yol}"),
                };
                Ok((200, c.to_string()))
            })
        }

        pub fn ekle(&self, tel: &str, ad: &str, soyad: &str, parola: &str) {
            self.0.lock().unwrap().uyeler.insert(tel.into(), (ad.into(), soyad.into(), parola.into()));
        }

        pub fn sayi(&self, yol: &str) -> usize {
            self.0.lock().unwrap().cagrilar.iter().filter(|(y, _)| y == yol).count()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEL: &str = "905334553132";

    #[test]
    fn parola_kurali() {
        let uzun = "a1".repeat(65);
        for (p, neden) in [
            ("1234567", "parola_kisa"),
            (uzun.as_str(), "parola_uzun"),
            ("12345678", "parola_kolay"),
            ("aaaaaaaa", "parola_kolay"),
            ("PassWord", "parola_kolay"),
            ("05334553132", "parola_kolay"),
            ("5334553132", "parola_kolay"),
            ("905334553132", "parola_kolay"),
            ("+90 533 455 31 32", "parola_kolay"),
        ] {
            assert_eq!(parola_sorunu(p, TEL), Some(neden), "{p}");
        }
        let emoji = "\u{1F600}\u{1F601}\u{1F602}\u{1F603}\u{1F604}\u{1F605}\u{1F606}\u{1F607}";
        for p in ["ışıklıev", " boşluklu ", "05321112233", emoji, &uzun[..128]] {
            assert_eq!(parola_sorunu(p, TEL), None, "{p}");
        }
    }

    #[test]
    fn istemci_cevaplari() {
        let m = Merkez { cihaz_anahtari: "k-1".into(), ..Default::default() };
        let p = Parola::yeni("gizli-parola");
        assert_eq!(format!("{p:?}"), "***");
        for (d, g) in [(200, "{}"), (200, r#"{"sonuc":"?"}"#), (200, r#"{"sonuc":"yeni"}"#), (403, r#"{"hata":"x"}"#), (429, "{}"), (200, "bozuk")] {
            let http: Box<Http> = Box::new(move |_, _| Ok((d, g.to_string())));
            let hatalar = [
                giris(Some(&m), &*http, TEL, &p).err(),
                tamam(Some(&m), &*http, TEL, &Is::Giris).err(),
                uyeler(Some(&m), &*http, "", 1).err(),
                sil(Some(&m), &*http, TEL).err(),
            ];
            for h in hatalar {
                let h = h.unwrap_or_else(|| panic!("{d} {g}: hata beklenirdi"));
                assert!(!h.contains("gizli") && !h.contains(TEL) && !h.contains("k-1"), "{h}");
            }
        }
        let s = sahte::SahteMerkez::default();
        assert!(giris(None, &*s.http(), TEL, &p).is_err() && s.sayi("/api/uye-giris") == 0);
        assert_eq!(giris(Some(&m), &*s.http(), TEL, &p), Ok(GirisCevabi::Hatali));
        assert_eq!(s.0.lock().unwrap().cagrilar[0].1, json!({"telefon": TEL, "parola": "gizli-parola", "cihaz_anahtari": "k-1"}));
    }
}
