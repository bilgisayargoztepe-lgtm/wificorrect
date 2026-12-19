//! Giriş sayfası sertifikası (spec 2026-12-19 "HTTPS"): cihaz adı ve `/api/sertifika`. Let's Encrypt'e istek gitmez.
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};

use super::*;
use crate::altin::Kayit;
use crate::api::testler::{kur, post, D, SSH, WG, WG2};

const NEDEN: &str = "üyelik: yeni özellik";

fn ssl(args: &[&str]) {
    let o = Command::new("openssl").args(args).output().unwrap();
    assert!(o.status.success(), "openssl {args:?}: {}", String::from_utf8_lossy(&o.stderr));
}

fn anahtar(dizin: &Path, ad: &str) -> String {
    let y = dizin.join(ad).to_string_lossy().into_owned();
    ssl(&["genpkey", "-algorithm", "EC", "-pkeyopt", "ec_paramgen_curve:P-256", "-out", &y]);
    y
}

fn csr(dizin: &Path, anahtar: &str, cn: &str, san: &str) -> String {
    let y = dizin.join("t.csr");
    ssl(&["req", "-new", "-key", anahtar, "-subj", &format!("/CN={cn}"), "-addext", &format!("subjectAltName={san}"), "-out", y.to_str().unwrap()]);
    std::fs::read_to_string(y).unwrap()
}

struct S {
    d: D,
    n: i64,
    k: String,
    /// testin anahtar/CSR dosyaları
    ssl: PathBuf,
}

fn hazirla() -> S {
    let mut d = kur(None);
    let y = Yollar::kokte(&d.tmp.join("sertifika"));
    for p in [&y.istek, &y.sonuc, &y.webroot] {
        std::fs::create_dir_all(p).unwrap();
    }
    d.api.sertifika_yollari = y;
    let (n, _) = d.v.musteri_ekle("", None).unwrap();
    let (_, k) = d.v.cihaz_bagla(n, WG, SSH, "", "", "").unwrap();
    let ssl = d.tmp.join("ssl");
    std::fs::create_dir_all(&ssl).unwrap();
    S { d, n, k, ssl }
}

impl S {
    fn sor(&self, ek: Value) -> (u16, Value) {
        let mut g = json!({"cihaz_anahtari": self.k});
        for (a, b) in ek.as_object().unwrap() {
            g[a] = b.clone();
        }
        // her çağrı ayrı dakikada: IP sınırına takılmasın
        post(&self.d, "/api/sertifika", &g)
    }
    fn ad(&self) -> String {
        let (d, v) = self.sor(json!({}));
        assert_eq!((d, v["sonuc"].as_str()), (200, Some("ad")), "{v}");
        v["ad"].as_str().unwrap().to_string()
    }
    fn istekler(&self) -> Vec<String> {
        std::fs::read_dir(&self.d.api.sertifika_yollari.istek).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect()
    }
}

#[test]
fn ad_sabit_ve_rastgele() {
    let _k = Kayit::altinsiz(NEDEN);
    let s = hazirla();
    let ad = s.ad();
    let bas = ad.strip_suffix(".giris.wificorrect.com").expect("ad soneki");
    assert!(bas.len() == 16 && bas.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()), "{ad}");
    assert!(ad_gecerli(&ad) && !ad_gecerli("../x.giris.wificorrect.com") && !ad_gecerli("*.giris.wificorrect.com"));
    assert_eq!(s.ad(), ad);
    let (n2, _) = s.d.v.musteri_ekle("", None).unwrap();
    let (c2, _) = s.d.v.cihaz_bagla(n2, WG2, SSH, "", "", "").unwrap();
    assert_ne!(s.d.v.sertifika_adi(c2).unwrap(), ad);
}

#[test]
fn csr_yalniz_kendi_adina() {
    let _k = Kayit::altinsiz(NEDEN);
    let s = hazirla();
    let ad = s.ad();
    let a = anahtar(&s.ssl, "a.key");
    let baska = "abcdefghijklmnop.giris.wificorrect.com";
    let saglam = csr(&s.ssl, &a, &ad, &format!("DNS:{ad}"));
    let mut bozuk_imza = saglam.clone().into_bytes();
    let orta = bozuk_imza.len() - 60; // imzanın içinde bir base64 karakteri
    bozuk_imza[orta] = if bozuk_imza[orta] == b'A' { b'B' } else { b'A' };
    for c in [
        csr(&s.ssl, &a, baska, &format!("DNS:{baska}")),
        csr(&s.ssl, &a, &ad, &format!("DNS:{ad},DNS:{baska}")),
        csr(&s.ssl, &a, &ad, &format!("DNS:{baska}")),
        csr(&s.ssl, &a, &ad, &format!("DNS:{ad},IP:1.2.3.4")),
        csr(&s.ssl, &a, "*.giris.wificorrect.com", "DNS:*.giris.wificorrect.com"),
        String::from_utf8(bozuk_imza).unwrap(),
        "bozuk".to_string(),
        String::new(),
    ] {
        assert_eq!(s.sor(json!({"csr": c})).0, 400, "{c}");
    }
    assert_eq!(s.sor(json!({"csr": 5})).0, 400);
    assert!(s.istekler().is_empty());
    assert_eq!(csr_adi(&saglam).as_deref(), Some(ad.as_str()));
}

#[test]
fn istek_dosyasi_ve_bekliyor() {
    let _k = Kayit::altinsiz(NEDEN);
    let s = hazirla();
    let ad = s.ad();
    let a = anahtar(&s.ssl, "a.key");
    let c = csr(&s.ssl, &a, &ad, &format!("DNS:{ad}"));
    assert_eq!(s.sor(json!({"csr": c})), (200, json!({"sonuc": "bekliyor"})));
    assert_eq!(s.istekler(), [format!("{ad}.csr")]);
    let yol = s.d.api.sertifika_yollari.istek.join(format!("{ad}.csr"));
    assert_eq!(csr_adi(&std::fs::read_to_string(&yol).unwrap()).as_deref(), Some(ad.as_str()));
    // iş dosyayı aldı; 6 saat dolmadan yeniden yazılmaz
    std::fs::remove_file(&yol).unwrap();
    s.d.saat.ilerlet(6.0 * 3600.0 - 10.0);
    assert_eq!(s.sor(json!({"csr": c})).1["sonuc"], "bekliyor");
    assert!(s.istekler().is_empty());
    s.d.saat.ilerlet(20.0);
    assert_eq!(s.sor(json!({"csr": c})).1["sonuc"], "bekliyor");
    assert_eq!(s.istekler().len(), 1);
}

#[test]
fn sonuc_hazirsa_zincir() {
    let _k = Kayit::altinsiz(NEDEN);
    let s = hazirla();
    let ad = s.ad();
    let (a, b) = (anahtar(&s.ssl, "a.key"), anahtar(&s.ssl, "b.key"));
    let pem = s.d.api.sertifika_yollari.sonuc.join(format!("{ad}.pem"));
    let imzala = |k: &str| ssl(&["req", "-x509", "-key", k, "-subj", &format!("/CN={ad}"), "-days", "90", "-out", pem.to_str().unwrap()]);
    let c = csr(&s.ssl, &a, &ad, &format!("DNS:{ad}"));
    imzala(&b);
    assert_eq!(s.sor(json!({"csr": c})).1["sonuc"], "bekliyor", "başka anahtarın sertifikası verilmez");
    imzala(&a);
    let (d, v) = s.sor(json!({"csr": c}));
    assert_eq!((d, v["sonuc"].as_str()), (200, Some("tamam")));
    assert_eq!(v["zincir"].as_str().unwrap(), std::fs::read_to_string(&pem).unwrap());
}

#[test]
fn red_alti_saat() {
    let _k = Kayit::altinsiz(NEDEN);
    let s = hazirla();
    let ad = s.ad();
    let a = anahtar(&s.ssl, "a.key");
    let c = csr(&s.ssl, &a, &ad, &format!("DNS:{ad}"));
    s.sor(json!({"csr": c}));
    let y = &s.d.api.sertifika_yollari;
    std::fs::remove_file(y.istek.join(format!("{ad}.csr"))).unwrap();
    std::fs::write(y.sonuc.join(format!("{ad}.hata")), "").unwrap();
    assert_eq!(s.sor(json!({"csr": c})), (200, json!({"sonuc": "hata", "kod": "red"})));
    assert!(s.istekler().is_empty());
    s.d.saat.ilerlet(6.0 * 3600.0 + 1.0);
    assert_eq!(s.sor(json!({"csr": c})).1["sonuc"], "bekliyor");
    assert_eq!(s.istekler().len(), 1);
    assert!(!y.sonuc.join(format!("{ad}.hata")).exists());
}

#[test]
fn yetkisiz() {
    let _k = Kayit::altinsiz(NEDEN);
    let s = hazirla();
    let sms = |k: &str| post(&s.d, "/api/sms", &json!({"cihaz_anahtari": k, "telefon": "905334553132", "kod": "123456"}));
    let ser = |k: &str| post(&s.d, "/api/sertifika", &json!({"cihaz_anahtari": k}));
    assert_eq!(ser("yok"), sms("yok"));
    assert_eq!(ser("yok").0, 401);
    s.d.v.askiya_al(s.n, true).unwrap();
    assert_eq!(ser(&s.k), sms(&s.k));
    assert_eq!(ser(&s.k).0, 403);
}
