//! Misafir üyeliği (spec 2026-12-19): işletmeye özel üyeler. Birincil anahtar (işletme, telefon): aynı numara iki
//! işletmede iki ayrı üyedir. Parola yalnızca tuzlu özet olarak saklanır; hiçbir satır türünde ve cevapta yoktur.
use std::collections::HashMap;
use std::sync::Mutex;

use chrono::Duration;
use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::guvenlik;
use crate::ortak;
use crate::veri::{Hata, Sonuc, Veri};

pub const PAROLA_EN_AZ: usize = 8;
pub const PAROLA_EN_COK: usize = 128;
pub const AD_EN_COK: usize = 40;
pub const SAYFA_BOYU: i64 = 50;
/// Bu kadar gün giriş yapmayan üye silinir.
pub const ESKI_GUN: i64 = 730;
pub const KILIT_DENEME: usize = 5;
pub const KILIT_SN: f64 = 900.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Uye {
    pub telefon: String,
    pub ad: String,
    pub soyad: String,
    pub olusturma: String,
    pub son_giris: String,
}

#[derive(Debug, PartialEq)]
pub enum Kayit {
    Yeni,
    Zaten(Uye),
}

const SUTUNLAR: &str = "telefon, ad, soyad, olusturma, son_giris";

fn satir(r: &Row) -> rusqlite::Result<Uye> {
    Ok(Uye { telefon: r.get(0)?, ad: r.get(1)?, soyad: r.get(2)?, olusturma: r.get(3)?, son_giris: r.get(4)? })
}

fn bul(c: &Connection, musteri: i64, tel: &str) -> Sonuc<Option<Uye>> {
    Ok(c.query_row(&format!("SELECT {SUTUNLAR} FROM uye WHERE musteri = ? AND telefon = ?"), params![musteri, tel], satir).optional()?)
}

pub fn parola_uygun(p: &str) -> bool {
    (PAROLA_EN_AZ..=PAROLA_EN_COK).contains(&p.chars().count())
}

fn parola_denetle(p: &str) -> Sonuc<()> {
    if parola_uygun(p) {
        Ok(())
    } else {
        Err(Hata::Deger(format!("Parola {PAROLA_EN_AZ}–{PAROLA_EN_COK} karakter olmalı.")))
    }
}

/// Arama için küçük harf: Türkçe İ/I ayrı (`to_lowercase` "İ"yi iki karaktere böler).
fn kucuk(s: &str) -> String {
    s.chars()
        .flat_map(|c| match c {
            'İ' => vec!['i'],
            'I' => vec!['ı'],
            _ => c.to_lowercase().collect(),
        })
        .collect()
}

/// Aranan numara parçası: boşluk, `+` ve baştaki 0 atılır (kayıt `905…` biçimindedir); numara değilse None.
fn aranan_numara(s: &str) -> Option<String> {
    let r: String = s.chars().filter(|c| !matches!(c, ' ' | '+' | '-' | '(' | ')')).collect();
    let r = r.trim_start_matches('0');
    (!r.is_empty() && r.bytes().all(|b| b.is_ascii_digit())).then(|| r.to_string())
}

impl Veri {
    /// Yeni üye; numara bu işletmede zaten üyeyse hiçbir şey değişmez ve var olan üye döner. Kararı tek INSERT verir:
    /// iki telefondan aynı anda kayıt tek üyelik oluşturur.
    pub fn uye_kaydet(&self, musteri: i64, tel: &str, ad: &str, soyad: &str, parola: &str, onay_metin: &str) -> Sonuc<Kayit> {
        parola_denetle(parola)?;
        let (tuz, ozet, yineleme) = guvenlik::yeni_kayit(parola); // yavaş: kilidin dışında
        let simdi = self.simdi();
        self.islem(|tx| {
            let n = tx.execute(
                "INSERT INTO uye (musteri, telefon, ad, soyad, tuz, ozet, yineleme, olusturma, son_giris, onay_zamani, onay_metin) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?8, ?9) ON CONFLICT(musteri, telefon) DO NOTHING",
                params![musteri, tel, ad, soyad, tuz, ozet, yineleme, simdi, onay_metin],
            )?;
            if n == 1 {
                return Ok(Kayit::Yeni);
            }
            bul(tx, musteri, tel)?.map(Kayit::Zaten).ok_or_else(|| Hata::Db("üye kaydedilemedi".into()))
        })
    }

    /// Olmayan üyede de aynı süre geçer (üyelik yanıt süresinden anlaşılmasın).
    pub fn uye_parola_dogru(&self, musteri: i64, tel: &str, parola: &str) -> Sonuc<bool> {
        let kayit: Option<(String, String, u32)> = self
            .kilit()
            .query_row("SELECT tuz, ozet, yineleme FROM uye WHERE musteri = ? AND telefon = ?", params![musteri, tel], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .optional()?;
        let Some((tuz, ozet, yineleme)) = kayit else {
            guvenlik::bos_dogrulama(parola);
            return Ok(false);
        };
        Ok(guvenlik::dogru(parola, &tuz, &ozet, yineleme))
    }

    /// Doğrulanmış girişi yazar; üye yoksa (arada silindiyse) None.
    pub fn uye_giris(&self, musteri: i64, tel: &str) -> Sonuc<Option<Uye>> {
        let simdi = self.simdi();
        self.islem(|tx| {
            tx.execute("UPDATE uye SET son_giris = ? WHERE musteri = ? AND telefon = ?", params![simdi, musteri, tel])?;
            bul(tx, musteri, tel)
        })
    }

    pub fn uye_parola_koy(&self, musteri: i64, tel: &str, parola: &str) -> Sonuc<Option<Uye>> {
        parola_denetle(parola)?;
        let (tuz, ozet, yineleme) = guvenlik::yeni_kayit(parola);
        let simdi = self.simdi();
        self.islem(|tx| {
            tx.execute(
                "UPDATE uye SET tuz = ?, ozet = ?, yineleme = ?, son_giris = ? WHERE musteri = ? AND telefon = ?",
                params![tuz, ozet, yineleme, simdi, musteri, tel],
            )?;
            bul(tx, musteri, tel)
        })
    }

    /// İşletmenin üyeleri, son giriş yeni önce; `sayfa` 1'den başlar. Dönen sayı aramaya uyanların toplamıdır.
    pub fn uyeler(&self, musteri: i64, ara: &str, sayfa: i64) -> Sonuc<(Vec<Uye>, i64)> {
        let hepsi: Vec<Uye> = {
            let c = self.kilit();
            let mut st = c.prepare(&format!("SELECT {SUTUNLAR} FROM uye WHERE musteri = ? ORDER BY son_giris DESC, telefon"))?;
            let s = st.query_map([musteri], satir)?.collect::<rusqlite::Result<_>>()?;
            s
        };
        // süzme burada: SQLite LIKE Türkçe harflerde büyük/küçük ayırır
        let (metin, numara) = (kucuk(ara.trim()), aranan_numara(ara));
        let uyan: Vec<Uye> = hepsi
            .into_iter()
            .filter(|u| {
                metin.is_empty()
                    || kucuk(&format!("{} {}", u.ad, u.soyad)).contains(&metin)
                    || numara.as_ref().is_some_and(|n| u.telefon.contains(n.as_str()))
            })
            .collect();
        let toplam = uyan.len() as i64;
        let atla = (sayfa.max(1) - 1).saturating_mul(SAYFA_BOYU) as usize;
        Ok((uyan.into_iter().skip(atla).take(SAYFA_BOYU as usize).collect(), toplam))
    }

    pub fn uye_sil(&self, musteri: i64, tel: &str) -> Sonuc<bool> {
        self.islem(|tx| Ok(tx.execute("DELETE FROM uye WHERE musteri = ? AND telefon = ?", params![musteri, tel])? == 1))
    }

    pub fn uye_sayisi(&self, musteri: i64) -> Sonuc<i64> {
        Ok(self.kilit().query_row("SELECT COUNT(*) FROM uye WHERE musteri = ?", [musteri], |r| r.get(0))?)
    }

    /// `ESKI_GUN` gündür giriş yapmayan üyeleri siler (zamanlar aynı biçim ve dilimde: metin sırası zaman sırasıdır).
    pub fn uye_eskileri_sil(&self) -> Sonuc<usize> {
        let sinir = ortak::now_iso(self.simdi_sn() - Duration::days(ESKI_GUN).num_seconds() as f64);
        self.islem(|tx| Ok(tx.execute("DELETE FROM uye WHERE son_giris < ?", [sinir])?))
    }
}

/// Günde bir kez eski üyeleri siler (sağlık turu 5 dakikada bir çağırır); çalıştıysa silinen sayı.
pub fn gunluk_temizlik(veri: &Veri) -> Sonuc<Option<usize>> {
    if !veri.gunluk_bayrak("uye_temizlik", &veri.bugun().to_string())? {
        return Ok(None);
    }
    veri.uye_eskileri_sil().map(Some)
}

/// Yanlış parola kilidi: işletme + numara başına. `GirisKilidi` IP de saydığı için kullanılmaz (bütün kafe tek IP'dir).
#[derive(Default)]
pub struct ParolaKilidi {
    f: Mutex<HashMap<(i64, String), Vec<f64>>>,
}

impl ParolaKilidi {
    /// Denemeyi doğrulamadan önce sayar; kilitliyse kalan dakika.
    pub fn dene(&self, musteri: i64, tel: &str, simdi: f64) -> Result<(), i64> {
        let mut f = ortak::kilitle(&self.f);
        f.retain(|_, v| {
            v.retain(|t| *t > simdi - KILIT_SN);
            !v.is_empty()
        });
        let v = f.entry((musteri, tel.to_string())).or_default();
        if v.len() >= KILIT_DENEME {
            return Err((((v[0] + KILIT_SN - simdi) / 60.0).ceil() as i64).max(1));
        }
        v.push(simdi);
        Ok(())
    }

    pub fn ac(&self, musteri: i64, tel: &str) {
        ortak::kilitle(&self.f).remove(&(musteri, tel.to_string()));
    }
}

#[cfg(test)]
#[path = "uye_testler.rs"]
mod testler;
