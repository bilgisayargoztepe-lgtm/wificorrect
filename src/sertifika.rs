//! Misafir giriş sayfasının HTTPS sertifikası (spec 2026-12-19 "HTTPS"). Ad merkezden gelir (`<rastgele>.giris.wificorrect.com`),
//! misafir ağında dnsmasq onu cihaza çözer. Özel anahtar burada üretilir ve cihazdan çıkmaz: merkeze yalnızca imza isteği
//! (CSR) gider, zincir geri gelir. Yeni çift kendi klasörüne yazılır, `etkin` bağı en son ve atomik değişir: yarım kalan
//! yazma çalışan sertifikayı bozmaz.

use crate::ayar::Config;
use crate::merkez::{HttpOdunc as Http, Merkez};
use crate::ortak::{self, RunnerOdunc as Runner};
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const SONEK: &str = ".giris.wificorrect.com";
const AD_UZUNLUK: usize = 16;
/// 90 günlük sürenin üçte biri kalınca yenilenir.
const YENILE_GUN: i64 = 30;
/// Merkez ret verdiyse (Let's Encrypt doğrulaması geçmedi) bu kadar beklenir; merkez de aynı süreyi uygular.
const RED_SN: f64 = 6.0 * 3600.0;

pub struct Yollar {
    pub dizin: PathBuf,
    /// dnsmasq'ın okuduğu tek satır (`conf-file`): ad → cihazın misafir ağındaki adresi. Yoksa dnsmasq açılmaz.
    pub dnsmasq: PathBuf,
}

impl Yollar {
    pub fn sistem() -> Yollar {
        Yollar { dizin: "/etc/wificorrect/sertifika".into(), dnsmasq: "/etc/wificorrect/giris-adi.conf".into() }
    }

    fn etkin(&self) -> PathBuf {
        self.dizin.join("etkin")
    }

    fn bekleyen_anahtar(&self) -> PathBuf {
        self.dizin.join("bekleyen.key")
    }

    fn bekleyen_ad(&self) -> PathBuf {
        self.dizin.join("bekleyen.ad")
    }

    fn red(&self) -> PathBuf {
        self.dizin.join("red")
    }
}

/// Kullanımdaki çift (PEM).
#[derive(Clone, Debug, PartialEq)]
pub struct Etkin {
    pub ad: String,
    pub zincir: Vec<u8>,
    pub anahtar: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Durum {
    Gerekmez,
    Bekliyor,
    Yenilendi,
    Red,
}

/// Ad dnsmasq ayarına ve openssl argümanına girer: merkezden gelse de biçimi denetlenir.
fn ad_gecerli(ad: &str) -> bool {
    ad.strip_suffix(SONEK).is_some_and(|b| b.len() == AD_UZUNLUK && b.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
}

/// openssl (kabuksuz, girdi standart girdiden) → standart çıktı; hata çıkışında None.
fn openssl(args: &[&str], girdi: &[u8]) -> Option<Vec<u8>> {
    let mut c = Command::new("openssl").args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let _ = c.stdin.take()?.write_all(girdi); // girdiyi okumadan çıkarsa sonucu çıkış kodu söyler
    let o = c.wait_with_output().ok()?;
    (o.status.success() && !o.stdout.is_empty()).then_some(o.stdout)
}

fn cift_uyuyor(zincir: &[u8], anahtar: &[u8]) -> bool {
    let z = openssl(&["x509", "-noout", "-pubkey"], zincir);
    z.is_some() && z == openssl(&["pkey", "-pubout"], anahtar)
}

/// Kullanımdaki çift; yoksa ya da anahtar sertifikaya uymuyorsa None. Süresine bakılmaz (saat doğrulanmamış olabilir).
pub fn etkin(y: &Yollar) -> Option<Etkin> {
    // bağ bir kez çözülür: okurken değişirse iki klasör karışmasın
    let d = std::fs::canonicalize(y.etkin()).ok()?;
    let ad = std::fs::read_to_string(d.join("ad")).ok()?.trim().to_string();
    let e = Etkin { zincir: std::fs::read(d.join("zincir.pem")).ok()?, anahtar: std::fs::read(d.join("anahtar.pem")).ok()?, ad };
    (ad_gecerli(&e.ad) && cift_uyuyor(&e.zincir, &e.anahtar)).then_some(e)
}

/// Sertifikanın bitişi (epoch).
fn bitis(zincir: &[u8]) -> Option<f64> {
    let s = String::from_utf8(openssl(&["x509", "-noout", "-enddate", "-dateopt", "iso_8601"], zincir)?).ok()?;
    // "notAfter=2027-03-19 12:00:00Z" (UTC); parse_time Türkiye saati sayar
    crate::kayit::parse_time(s.trim().strip_prefix("notAfter=")?.strip_suffix('Z')?).map(|t| t + 3.0 * 3600.0)
}

/// Kullanımdaki sertifikanın kalan tam günü (bittiyse eksi); sertifika yoksa None.
pub fn kalan_gun(y: &Yollar, now: f64) -> Option<i64> {
    Some(((bitis(&std::fs::read(y.etkin().join("zincir.pem")).ok()?)? - now) / 86_400.0).floor() as i64)
}

fn io<T>(ne: &str, r: std::io::Result<T>) -> Result<T, String> {
    r.map_err(|e| format!("sertifika {ne}: {e}"))
}

/// dnsmasq satırı değiştiyse yazılır ve dnsmasq yeniden başlatılır (`conf-file` SIGHUP ile okunmaz).
fn dnsmasq_yaz(y: &Yollar, metin: &str, komut: &Runner<'_>) -> Result<(), String> {
    if std::fs::read_to_string(&y.dnsmasq).is_ok_and(|s| s == metin) {
        return Ok(());
    }
    io("dnsmasq satırı", ortak::write_atomic_mode(&y.dnsmasq, metin.as_bytes(), 0o644))?;
    if !komut(&["systemctl", "restart", "dnsmasq"].map(String::from)) {
        let _ = std::fs::remove_file(&y.dnsmasq); // sonraki turda yeniden denensin
        let _ = ortak::write_atomic_mode(&y.dnsmasq, b"", 0o644);
        return Err("dnsmasq yeniden başlatılamadı".into());
    }
    Ok(())
}

fn dnsmasq_satiri(ad: &str, router_ip: &str) -> String {
    format!("address=/{ad}/{router_ip}\n")
}

/// Yeni çift kendi klasörüne, sonra `etkin` bağı: okuyan ya eskiyi ya yeniyi bütün görür.
fn yerlestir(y: &Yollar, e: &Etkin, now: f64) -> Result<(), String> {
    let mut no = now as u64;
    while y.dizin.join(no.to_string()).exists() {
        no += 1;
    }
    let d = y.dizin.join(no.to_string());
    for (ad, icerik) in [("anahtar.pem", e.anahtar.as_slice()), ("zincir.pem", &e.zincir), ("ad", e.ad.as_bytes())] {
        io("yazma", ortak::write_atomic(&d.join(ad), icerik))?;
    }
    let gecici = y.dizin.join("etkin.yeni");
    let _ = std::fs::remove_file(&gecici);
    io("bağ", std::os::unix::fs::symlink(no.to_string(), &gecici))?;
    io("bağ", std::fs::rename(&gecici, y.etkin()))?;
    // eski ve yarım klasörler (özel anahtar kalmasın)
    for x in std::fs::read_dir(&y.dizin).into_iter().flatten().flatten() {
        let a = x.file_name().to_string_lossy().into_owned();
        if a != no.to_string() && a.bytes().all(|b| b.is_ascii_digit()) {
            let _ = std::fs::remove_dir_all(x.path());
        }
    }
    Ok(())
}

/// Bu ad için bekleyen anahtar; yoksa üretilir (PKCS#8, 600).
fn bekleyen(y: &Yollar, ad: &str) -> Result<Vec<u8>, String> {
    if std::fs::read_to_string(y.bekleyen_ad()).is_ok_and(|s| s == ad) {
        if let Ok(a) = std::fs::read(y.bekleyen_anahtar()) {
            return Ok(a);
        }
    }
    let a = openssl(&["genpkey", "-algorithm", "EC", "-pkeyopt", "ec_paramgen_curve:P-256"], b"").ok_or("anahtar üretilemedi")?;
    let _ = std::fs::remove_file(y.bekleyen_ad());
    io("anahtar", ortak::write_atomic(&y.bekleyen_anahtar(), &a))?;
    io("ad", ortak::write_atomic(&y.bekleyen_ad(), ad.as_bytes()))?;
    Ok(a)
}

fn bekleyeni_sil(y: &Yollar) {
    for f in [y.bekleyen_ad(), y.bekleyen_anahtar(), y.red()] {
        let _ = std::fs::remove_file(f);
    }
}

fn sor(m: &Merkez, csr: Option<&str>, http: &Http<'_>) -> Result<Value, String> {
    let mut g = json!({"cihaz_anahtari": m.cihaz_anahtari});
    if let Some(c) = csr {
        g["csr"] = c.into();
    }
    let (d, v) = crate::merkez::cagir(http, "/api/sertifika", &g)?;
    if d != 200 {
        return Err(crate::merkez::hata(&v).map_or(format!("sertifika: HTTP {d}"), |(h, _)| format!("sertifika: {h}")));
    }
    Ok(v)
}

/// Gerekiyorsa yeni sertifika ister ya da hazırsa alır. Hata ve bekleme kullanımdaki çifte dokunmaz.
pub fn yenile(y: &Yollar, m: &Merkez, router_ip: &str, http: &Http<'_>, now: f64, komut: &Runner<'_>) -> Result<Durum, String> {
    let _k = io("kilit", ortak::dosya_kilidi(&y.dizin.join("kilit")))?; // 5 dk'lık iş ile gece işi çakışmasın
    if std::fs::read_to_string(y.red()).ok().and_then(|s| s.trim().parse::<f64>().ok()).is_some_and(|t| (0.0..RED_SN).contains(&(now - t))) {
        return Ok(Durum::Red);
    }
    let metin = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let ad = metin(&sor(m, None, http)?, "ad");
    if !ad_gecerli(&ad) {
        return Err("sertifika: merkezden geçersiz ad".into());
    }
    if etkin(y).is_some_and(|e| e.ad == ad) && kalan_gun(y, now).is_some_and(|g| g >= YENILE_GUN) {
        dnsmasq_yaz(y, &dnsmasq_satiri(&ad, router_ip), komut)?;
        return Ok(Durum::Gerekmez);
    }
    let anahtar = bekleyen(y, &ad)?;
    let anahtar_yolu = y.bekleyen_anahtar().to_string_lossy().into_owned();
    let csr = openssl(&["req", "-new", "-key", &anahtar_yolu, "-subj", &format!("/CN={ad}"), "-addext", &format!("subjectAltName=DNS:{ad}")], b"")
        .and_then(|c| String::from_utf8(c).ok())
        .ok_or("sertifika isteği üretilemedi")?;
    let v = sor(m, Some(&csr), http)?;
    match metin(&v, "sonuc").as_str() {
        "bekliyor" => Ok(Durum::Bekliyor),
        "hata" => {
            io("ret", ortak::write_atomic(&y.red(), format!("{now}\n").as_bytes()))?;
            Ok(Durum::Red)
        }
        "tamam" => {
            let yeni = Etkin { zincir: metin(&v, "zincir").into_bytes(), anahtar, ad };
            if !cift_uyuyor(&yeni.zincir, &yeni.anahtar) {
                return Err("sertifika: gelen zincir cihazın anahtarına uymuyor".into());
            }
            yerlestir(y, &yeni, now)?;
            bekleyeni_sil(y);
            dnsmasq_yaz(y, &dnsmasq_satiri(&yeni.ad, router_ip), komut)?;
            Ok(Durum::Yenilendi)
        }
        _ => Err("sertifika: merkezden geçersiz yanıt".into()),
    }
}

/// `ctl sertifika` (gece) ve `ctl saglik` (5 dk'da bir): gündüz yalnızca sertifika yokken ya da süresi bitmişken çalışır.
/// Yenilenen sertifika portal yeniden başlayınca okunur; ilk sertifikayı çalışan portal kendisi fark eder.
pub fn calistir(cfg: &Config, merkez_path: &Path, y: &Yollar, http: &Http<'_>, now: f64, gece: bool, komut: &Runner<'_>) -> Result<Durum, String> {
    let Some(m) = crate::merkez::oku(merkez_path) else { return Ok(Durum::Gerekmez) };
    let eski = etkin(y).is_some();
    if eski && !gece && kalan_gun(y, now).is_some_and(|g| g >= 0) {
        return Ok(Durum::Gerekmez);
    }
    crate::saat::hazir(cfg)?; // yanlış saatle süre hesaplanmaz
    let d = yenile(y, &m, &cfg.main.router_ip, http, now, komut)?;
    if d == Durum::Yenilendi && eski && !komut(&["systemctl", "restart", "wificorrect-portal"].map(String::from)) {
        return Err("portal yeniden başlatılamadı".into());
    }
    Ok(d)
}

/// Fabrika dönüşü: anahtarlar ve ad silinir (yeni işletme yeni ad alır). dnsmasq çağıran tarafından başlatılır.
pub fn sil(y: &Yollar) -> Result<(), String> {
    match std::fs::remove_dir_all(&y.dizin) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("sertifika silinemedi: {e}")),
        _ => {}
    }
    io("dnsmasq satırı", ortak::write_atomic_mode(&y.dnsmasq, b"", 0o644))
}

#[cfg(test)]
#[path = "sertifika_testler.rs"]
mod tests;
