//! Giriş sayfasının HTTPS sertifikası (spec 2026-12-19 "HTTPS"). Cihaz anahtarını kendisi üretir ve yalnızca CSR gönderir;
//! merkez (wcpanel) CSR'yi `istek/`e bırakır, certbot işi sonucu `sonuc/`a yazar. Genel `*.giris.wificorrect.com` bu
//! sunucuya çözüldüğü için HTTP-01 doğrulaması burada biter; misafir ağında aynı ad cihazın kendisidir.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::guvenlik::rastgele;
use crate::veri::{Sonuc, Veri};

pub const DIZIN: &str = "/var/lib/wificorrect/sertifika";
pub const SONEK: &str = ".giris.wificorrect.com";
const AD_HARFLERI: &str = "abcdefghijklmnopqrstuvwxyz0123456789";
const AD_UZUNLUK: usize = 16;
/// Aynı cihaz için iki certbot denemesi arası (ret hâlinde de: Let's Encrypt hata sınırı saatliktir).
pub const ISTEK_ARASI_SN: f64 = 6.0 * 3600.0;

pub struct Yollar {
    pub istek: PathBuf,
    pub sonuc: PathBuf,
    /// Caddy'nin `/.well-known/acme-challenge/` için sunduğu dizin
    pub webroot: PathBuf,
}

impl Yollar {
    pub fn kokte(kok: &Path) -> Yollar {
        Yollar { istek: kok.join("istek"), sonuc: kok.join("sonuc"), webroot: kok.join("webroot") }
    }

    pub fn uretim() -> Yollar {
        Yollar::kokte(Path::new(DIZIN))
    }
}

/// Merkezin verdiği biçimde ad (dosya adı ve certbot argümanı olarak da kullanılır).
pub fn ad_gecerli(ad: &str) -> bool {
    ad.strip_suffix(SONEK).is_some_and(|b| b.len() == AD_UZUNLUK && b.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
}

/// openssl (kabuksuz, girdi stdin'den) → (stdout, stderr); başarısız çıkışta None.
fn openssl(args: &[&str], girdi: &str) -> Option<(String, String)> {
    let mut c = Command::new("openssl").args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().ok()?;
    let _ = c.stdin.take()?.write_all(girdi.as_bytes()); // girdiyi okumadan çıkarsa sonucu çıkış kodu söyler
    let o = c.wait_with_output().ok()?;
    o.status.success().then(|| (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned()))
}

/// CSR'nin tek adı: imzası geçerli, konusu yalnızca `CN=<ad>`, SAN'ı yalnızca `DNS:<ad>` ve ad bizim biçimimizde.
pub fn csr_adi(csr_pem: &str) -> Option<String> {
    let (cikti, tani) = openssl(&["req", "-verify", "-noout", "-subject", "-nameopt", "RFC2253", "-text"], csr_pem)?;
    if !tani.contains("verify OK") && !cikti.contains("verify OK") {
        return None;
    }
    let satirlar: Vec<&str> = cikti.lines().map(str::trim).collect();
    let konular: Vec<&str> = satirlar.iter().filter_map(|l| l.strip_prefix("subject=")).collect();
    let [konu] = konular[..] else { return None };
    let ad = konu.trim().strip_prefix("CN=").filter(|a| ad_gecerli(a))?;
    let sanlar: Vec<usize> = (0..satirlar.len()).filter(|i| satirlar[*i].starts_with("X509v3 Subject Alternative Name:")).collect();
    let [san] = sanlar[..] else { return None };
    (satirlar.get(san + 1).copied() == Some(format!("DNS:{ad}").as_str())).then(|| ad.to_string())
}

/// Sertifika bu CSR'nin anahtarına mı ait.
pub fn ayni_anahtar(csr_pem: &str, zincir: &str) -> bool {
    let a = openssl(&["req", "-noout", "-pubkey"], csr_pem);
    let b = openssl(&["x509", "-noout", "-pubkey"], zincir);
    matches!((a, b), (Some(a), Some(b)) if a.0 == b.0 && a.0.contains("PUBLIC KEY"))
}

pub enum Cevap {
    Tamam(String),
    Bekliyor,
    Red,
}

fn yaz(yol: &Path, icerik: &str) -> std::io::Result<()> {
    let gecici = yol.with_extension("tmp");
    std::fs::write(&gecici, icerik)?;
    std::fs::rename(&gecici, yol)
}

/// Denetlenmiş CSR (`csr_adi` == `ad`): hazır sertifikayı döner ya da certbot işine bırakır.
pub fn iste(veri: &Veri, y: &Yollar, cid: i64, ad: &str, csr: &str, simdi: f64) -> Sonuc<std::io::Result<Cevap>> {
    let (pem, red) = (y.sonuc.join(format!("{ad}.pem")), y.sonuc.join(format!("{ad}.hata")));
    if let Ok(zincir) = std::fs::read_to_string(&pem) {
        if ayni_anahtar(csr, &zincir) {
            return Ok(Ok(Cevap::Tamam(zincir)));
        }
    }
    if !veri.sertifika_istendi(cid, simdi)? {
        return Ok(Ok(if red.exists() { Cevap::Red } else { Cevap::Bekliyor }));
    }
    let _ = std::fs::remove_file(&red);
    if let Err(h) = yaz(&y.istek.join(format!("{ad}.csr")), csr) {
        veri.sertifika_istek_geri_al(cid)?; // yazılamayan istek 6 saat bekletmesin
        return Ok(Err(h));
    }
    Ok(Ok(Cevap::Bekliyor))
}

/// Bekleyen istekleri certbot'tan geçirir (`wc-sertifika.service`, wcpanel). `komut`: argümanlar → çıkış kodu (çalışmadıysa
/// None). Her istek bir kez denenir ve silinir; başarısızlıkta eski sertifika durur. Dönen: hepsi tamamsa 0.
pub fn calistir(y: &Yollar, komut: &dyn Fn(&[&str]) -> Option<i32>) -> i32 {
    let kok = y.istek.parent().unwrap_or(Path::new(DIZIN));
    let (gecici, certbot) = (kok.join("gecici"), kok.join("certbot"));
    let mut dosyalar: Vec<PathBuf> = std::fs::read_dir(&y.istek).into_iter().flatten().flatten().map(|d| d.path()).collect();
    dosyalar.retain(|d| d.extension().is_some_and(|u| u == "csr"));
    dosyalar.sort();
    let mut kod = 0;
    for csr in dosyalar {
        let ad = csr.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
        if ad_gecerli(&ad) {
            let hazir = || -> Option<()> {
                let _ = std::fs::remove_dir_all(&gecici);
                std::fs::create_dir_all(&gecici).ok()?;
                let s = |p: PathBuf| p.to_string_lossy().into_owned();
                let zincir = gecici.join("zincir.pem");
                let (webroot, c, z) = (s(y.webroot.clone()), s(csr.clone()), s(zincir.clone()));
                let (cert, ara) = (s(gecici.join("sertifika.pem")), s(gecici.join("ara.pem")));
                let (ayar, is, gunluk) = (s(certbot.join("ayar")), s(certbot.join("is")), s(certbot.join("gunluk")));
                let k = komut(&[
                    "certbot", "certonly", "--non-interactive", "--agree-tos", "--register-unsafely-without-email", "--webroot", "-w", &webroot,
                    "--csr", &c, "--fullchain-path", &z, "--cert-path", &cert, "--chain-path", &ara, "--config-dir", &ayar, "--work-dir", &is,
                    "--logs-dir", &gunluk,
                ])?;
                (k == 0).then_some(())?;
                std::fs::rename(&zincir, y.sonuc.join(format!("{ad}.pem"))).ok()
            };
            let red = y.sonuc.join(format!("{ad}.hata"));
            if hazir().is_some() {
                let _ = std::fs::remove_file(&red);
                println!("sertifika alindi: {ad}");
            } else {
                let _ = std::fs::write(&red, "");
                crate::ortak::stderr_yaz(&format!("sertifika alinamadi: {ad} (ayrinti: {}/gunluk)", certbot.display()));
                kod = 1;
            }
        }
        // silinmeyen istek birimi durmadan yeniden başlatırdı
        if std::fs::remove_file(&csr).is_err() {
            kod = 1;
        }
    }
    let _ = std::fs::remove_dir_all(&gecici);
    kod
}

pub fn main_uretim() -> i32 {
    calistir(&Yollar::uretim(), &|k| Command::new(k[0]).args(&k[1..]).stdin(Stdio::null()).status().ok()?.code())
}

impl Veri {
    /// Cihazın giriş adı: ilk soruşta üretilir, bir daha değişmez.
    pub fn sertifika_adi(&self, cid: i64) -> Sonuc<String> {
        self.islem(|tx| {
            let oku = |tx: &rusqlite::Transaction| tx.query_row("SELECT ad FROM sertifika WHERE cihaz = ?", [cid], |r| r.get::<_, String>(0));
            match oku(tx) {
                Err(rusqlite::Error::QueryReturnedNoRows) => {}
                s => return Ok(s?),
            }
            let bas: String = (0..AD_UZUNLUK).map(|_| rastgele::choice(AD_HARFLERI)).collect();
            let ad = format!("{bas}{SONEK}"); // 36^16: çakışma UNIQUE hatası olur, cihaz yeniden sorar
            tx.execute("INSERT INTO sertifika (cihaz, ad) VALUES (?, ?)", rusqlite::params![cid, ad])?;
            Ok(ad)
        })
    }

    /// Yeni certbot isteği hakkı; alındıysa `ISTEK_ARASI_SN` boyunca bir daha verilmez.
    pub fn sertifika_istendi(&self, cid: i64, simdi: f64) -> Sonuc<bool> {
        self.islem(|tx| {
            Ok(tx.execute("UPDATE sertifika SET istek = ?1 WHERE cihaz = ?2 AND ?1 - istek >= ?3", rusqlite::params![simdi, cid, ISTEK_ARASI_SN])? == 1)
        })
    }

    fn sertifika_istek_geri_al(&self, cid: i64) -> Sonuc<()> {
        self.islem(|tx| {
            tx.execute("UPDATE sertifika SET istek = 0 WHERE cihaz = ?", [cid])?;
            Ok(())
        })
    }
}

#[cfg(test)]
#[path = "sertifika_testler.rs"]
mod testler;
