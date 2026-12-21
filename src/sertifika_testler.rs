use super::*;
use std::collections::VecDeque;
use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const AD: &str = "abcdefghijklmnop.giris.wificorrect.com";
const AD2: &str = "qrstuvwxyz012345.giris.wificorrect.com";
const GUN: f64 = 86_400.0;

fn calis(args: &[&str], girdi: &[u8]) -> Vec<u8> {
    openssl(args, girdi).unwrap_or_else(|| panic!("openssl {args:?}"))
}

/// Merkezin yerine: istekleri saklar; `tamam` istenirse CSR'yi geçici bir CA ile `gun` günlüğüne imzalar.
enum C {
    Bekliyor,
    Red,
    Tamam(i64),
    Baska,
}

struct Sahne {
    kok: PathBuf,
    y: Yollar,
    m: Merkez,
    ad: Mutex<String>,
    cevap: Mutex<VecDeque<C>>,
    istek: Mutex<Vec<String>>,
    komut: Mutex<Vec<String>>,
}

impl Sahne {
    fn yeni() -> Sahne {
        static N: AtomicUsize = AtomicUsize::new(0);
        let kok = std::env::temp_dir().join(format!("wfc-sertifika-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&kok);
        std::fs::create_dir_all(&kok).unwrap();
        let ca = calis(&["req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes", "-keyout", &format!("{}/ca.key", kok.display()), "-subj", "/CN=CA", "-days", "400"], b"");
        std::fs::write(kok.join("ca.pem"), ca).unwrap();
        let y = Yollar { dizin: kok.join("sertifika"), dnsmasq: kok.join("giris-adi.conf") };
        std::fs::write(&y.dnsmasq, "").unwrap(); // paket kurulumu boş bırakır
        let m = Merkez { numara: "4511643".into(), cihaz_anahtari: "k".into(), ..Default::default() };
        crate::merkez::kaydet(&kok.join("merkez.json"), &m).unwrap();
        Sahne { kok, y, m, ad: Mutex::new(AD.into()), cevap: Mutex::default(), istek: Mutex::default(), komut: Mutex::default() }
    }

    fn imzala(&self, csr: &str, gun: i64) -> String {
        let (ca, key) = (self.kok.join("ca.pem"), self.kok.join("ca.key"));
        String::from_utf8(calis(&["x509", "-req", "-CA", ca.to_str().unwrap(), "-CAkey", key.to_str().unwrap(), "-days", &gun.to_string()], csr.as_bytes())).unwrap()
    }

    fn cevapla(&self, govde: &str) -> Result<(u16, String), String> {
        self.istek.lock().unwrap().push(govde.to_string());
        let v: Value = serde_json::from_str(govde).unwrap();
        assert_eq!(v["cihaz_anahtari"], "k");
        let Some(csr) = v["csr"].as_str() else { return Ok((200, json!({"sonuc": "ad", "ad": *self.ad.lock().unwrap()}).to_string())) };
        let c = match self.cevap.lock().unwrap().pop_front().expect("beklenmeyen istek") {
            C::Bekliyor => json!({"sonuc": "bekliyor"}),
            C::Red => json!({"sonuc": "hata", "kod": "red"}),
            C::Tamam(gun) => json!({"sonuc": "tamam", "zincir": self.imzala(csr, gun)}),
            C::Baska => json!({"sonuc": "tamam", "zincir": std::fs::read_to_string(self.kok.join("ca.pem")).unwrap()}),
        };
        Ok((200, c.to_string()))
    }

    fn yenile(&self, now: f64) -> Result<Durum, String> {
        yenile(&self.y, &self.m, "10.50.0.1", &|yol: &str, g: &str| { assert_eq!(yol, "/api/sertifika"); self.cevapla(g) }, now, &|k: &[String]| { self.komut.lock().unwrap().push(k.join(" ")); true })
    }

    fn calistir(&self, cfg: &Config, now: f64, gece: bool) -> Result<Durum, String> {
        calistir(cfg, &self.kok.join("merkez.json"), &self.y, &|_: &str, g: &str| self.cevapla(g), now, gece, &|k: &[String]| { self.komut.lock().unwrap().push(k.join(" ")); true })
    }

    fn bekle(&self, c: C) {
        self.cevap.lock().unwrap().push_back(c);
    }
    fn istek_sayisi(&self) -> usize {
        self.istek.lock().unwrap().len()
    }
    fn komutlar(&self) -> Vec<String> {
        std::mem::take(&mut self.komut.lock().unwrap())
    }
    fn dnsmasq(&self) -> String {
        std::fs::read_to_string(&self.y.dnsmasq).unwrap()
    }
    /// `gun` günlük sertifikayla etkin hâl
    fn hazir(gun: i64) -> (Sahne, f64) {
        let s = Sahne::yeni();
        s.bekle(C::Tamam(gun));
        let t = ortak::wall();
        assert_eq!(s.yenile(t).unwrap(), Durum::Yenilendi);
        s.komutlar();
        (s, t)
    }
}

#[test]
fn ilk_alma() {
    let s = Sahne::yeni();
    let t = ortak::wall();
    assert!(etkin(&s.y).is_none() && kalan_gun(&s.y, t).is_none());
    s.bekle(C::Bekliyor);
    assert_eq!(s.yenile(t).unwrap(), Durum::Bekliyor);
    assert!(etkin(&s.y).is_none() && s.komutlar().is_empty() && s.dnsmasq().is_empty());
    let k = s.y.bekleyen_anahtar();
    assert_eq!(std::fs::metadata(&k).unwrap().permissions().mode() & 0o777, 0o600);
    let anahtar = std::fs::read(&k).unwrap();
    assert!(anahtar.starts_with(b"-----BEGIN PRIVATE KEY-----"));
    s.bekle(C::Tamam(90));
    assert_eq!(s.yenile(t + 300.0).unwrap(), Durum::Yenilendi);
    let e = etkin(&s.y).unwrap();
    assert_eq!((e.ad.as_str(), &e.anahtar), (AD, &anahtar), "bekleyen anahtar kullanılmalı");
    assert_eq!(s.dnsmasq(), format!("address=/{AD}/10.50.0.1\n"));
    assert_eq!(s.komutlar(), ["systemctl restart dnsmasq"]);
    assert_eq!(kalan_gun(&s.y, t + 60.0), Some(89));
    assert!(!k.exists());
    for f in ["anahtar.pem", "zincir.pem"] {
        assert_eq!(std::fs::metadata(s.y.etkin().join(f)).unwrap().permissions().mode() & 0o777, 0o600);
    }
    let g = s.istek.lock().unwrap();
    assert!(g.iter().all(|i| !i.contains("PRIVATE")) && g.iter().any(|i| i.contains("CERTIFICATE REQUEST")));
}

#[test]
fn ucte_bir_kalinca() {
    let (s, t) = Sahne::hazir(90);
    let once = etkin(&s.y).unwrap();
    assert_eq!(kalan_gun(&s.y, t + 59.0 * GUN - 3600.0), Some(31));
    assert_eq!(s.yenile(t + 59.0 * GUN - 3600.0).unwrap(), Durum::Gerekmez);
    assert_eq!(s.yenile(t + 60.0 * GUN - 3600.0).unwrap(), Durum::Gerekmez);
    s.bekle(C::Bekliyor);
    assert_eq!(s.yenile(t + 61.0 * GUN - 3600.0).unwrap(), Durum::Bekliyor);
    assert_eq!(etkin(&s.y).unwrap(), once);
    s.bekle(C::Tamam(200));
    assert_eq!(s.yenile(t + 62.0 * GUN).unwrap(), Durum::Yenilendi);
    let yeni = etkin(&s.y).unwrap();
    assert!(yeni.anahtar != once.anahtar && yeni.zincir != once.zincir);
    assert!(s.komutlar().is_empty(), "ad aynı: dnsmasq yeniden başlatılmaz");
    // eski klasör (özel anahtarıyla) kalmaz
    assert_eq!(std::fs::read_dir(&s.y.dizin).unwrap().flatten().filter(|d| d.file_type().unwrap().is_dir()).count(), 1);
}

#[test]
fn uyusmayan_cift() {
    let (s, t) = Sahne::hazir(20);
    let once = etkin(&s.y).unwrap();
    s.bekle(C::Baska);
    assert!(s.yenile(t).unwrap_err().contains("uymuyor"));
    assert_eq!(etkin(&s.y).unwrap(), once);
    // ilk alışta da: hiçbir şey etkinleşmez
    let s = Sahne::yeni();
    s.bekle(C::Baska);
    assert!(s.yenile(t).is_err());
    assert!(etkin(&s.y).is_none() && s.dnsmasq().is_empty());
}

#[test]
fn yarim_yazma() {
    let (s, t) = Sahne::hazir(20);
    let once = etkin(&s.y).unwrap();
    // kesilen yazmadan kalan klasör ve bağ
    let yarim = s.y.dizin.join((t as u64 + 100).to_string());
    std::fs::create_dir_all(&yarim).unwrap();
    std::fs::write(yarim.join("anahtar.pem"), "yarım").unwrap();
    std::os::unix::fs::symlink("yok", s.y.dizin.join("etkin.yeni")).unwrap();
    assert_eq!(etkin(&s.y).unwrap(), once);
    s.bekle(C::Tamam(90));
    assert_eq!(s.yenile(t + 100.0).unwrap(), Durum::Yenilendi);
    assert_ne!(etkin(&s.y).unwrap(), once);
    assert!(!yarim.exists() && std::fs::symlink_metadata(s.y.etkin()).unwrap().file_type().is_symlink());
    // anahtarı başka sertifikanınki olan klasör etkin sayılmaz
    std::fs::write(s.y.etkin().join("anahtar.pem"), &once.anahtar).unwrap();
    assert!(etkin(&s.y).is_none());
}

#[test]
fn saat_dogrulanmadi() {
    let (s, t) = Sahne::hazir(20);
    let cfg = Config::parse(&format!("[main]\nlog_root = '{0}/5651'\nstate_root = '{0}/state'\n", s.kok.display())).unwrap();
    let n = s.istek_sayisi();
    let d = |a: &str| s.kok.join(a);
    crate::saat::DENEME.with(|x| {
        *x.borrow_mut() = Some(crate::saat::Yollar {
            durum: d("saat.json"), kilit: d("saat.kilit"), isaret: d("dogru"), senkron: d("senkron"), rtc: d("rtc"), taban: vec![],
            acilis: d("boot_id"), gun_kapat: d("gk"), cekirdek: false,
        })
    });
    let r = s.calistir(&cfg, t, true);
    crate::saat::DENEME.with(|x| *x.borrow_mut() = None);
    assert!(r.unwrap_err().contains("saat"));
    assert!(etkin(&s.y).is_some() && s.istek_sayisi() == n);
}

#[test]
fn gunduz_yalniz_sertifika_yokken_ya_da_bitince() {
    let s = Sahne::yeni();
    let cfg = Config::parse(&format!("[main]\nlog_root = '{0}/5651'\nstate_root = '{0}/state'\n", s.kok.display())).unwrap();
    let t = ortak::wall();
    s.bekle(C::Tamam(20));
    // ilk alış: portal yeniden başlatılmaz (çalışan portal kendisi açar)
    assert_eq!(s.calistir(&cfg, t, false).unwrap(), Durum::Yenilendi);
    assert_eq!(s.komutlar(), ["systemctl restart dnsmasq"]);
    let n = s.istek_sayisi();
    assert_eq!(s.calistir(&cfg, t + 60.0, false).unwrap(), Durum::Gerekmez);
    assert_eq!(s.istek_sayisi(), n, "gündüz geçerli sertifikayla merkeze sorulmaz");
    // gece: yenilenir, portal yeniden başlar
    s.bekle(C::Tamam(20));
    assert_eq!(s.calistir(&cfg, t + 60.0, true).unwrap(), Durum::Yenilendi);
    assert_eq!(s.komutlar(), ["systemctl restart wificorrect-portal"]);
    // süresi bitmiş sertifika geceyi beklemez
    s.bekle(C::Bekliyor);
    assert_eq!(s.calistir(&cfg, t + 21.0 * GUN, false).unwrap(), Durum::Bekliyor);
    // bağlı olmayan cihaz sormaz
    std::fs::remove_file(s.kok.join("merkez.json")).unwrap();
    let n = s.istek_sayisi();
    assert_eq!(s.calistir(&cfg, t + 21.0 * GUN, true).unwrap(), Durum::Gerekmez);
    assert_eq!(s.istek_sayisi(), n);
}

#[test]
fn ad_degisti() {
    let (s, t) = Sahne::hazir(90);
    *s.ad.lock().unwrap() = AD2.into();
    s.bekle(C::Bekliyor);
    assert_eq!(s.yenile(t).unwrap(), Durum::Bekliyor);
    let ilk = std::fs::read(s.y.bekleyen_anahtar()).unwrap();
    s.bekle(C::Tamam(90));
    assert_eq!(s.yenile(t + 300.0).unwrap(), Durum::Yenilendi);
    let e = etkin(&s.y).unwrap();
    assert_eq!((e.ad.as_str(), e.anahtar), (AD2, ilk));
    assert_eq!(s.dnsmasq(), format!("address=/{AD2}/10.50.0.1\n"));
    assert_eq!(s.komutlar(), ["systemctl restart dnsmasq"]);
    // merkezden gelen ad dnsmasq ayarına yazılır: biçimi bozuksa hiçbir şey değişmez
    for k in ["x/8.8.8.8\nserver=1.1.1.1", "kisa.giris.wificorrect.com", "ABCDEFGHIJKLMNOP.giris.wificorrect.com", ""] {
        *s.ad.lock().unwrap() = k.into();
        assert!(s.yenile(t + 600.0).unwrap_err().contains("geçersiz ad"), "{k}");
    }
    assert_eq!(s.dnsmasq(), format!("address=/{AD2}/10.50.0.1\n"));
}

#[test]
fn red_beklemesi() {
    let s = Sahne::yeni();
    let t = ortak::wall();
    s.bekle(C::Red);
    assert_eq!(s.yenile(t).unwrap(), Durum::Red);
    let n = s.istek_sayisi();
    assert_eq!(s.yenile(t + 6.0 * 3600.0 - 60.0).unwrap(), Durum::Red);
    assert_eq!(s.istek_sayisi(), n);
    s.bekle(C::Tamam(90));
    assert_eq!(s.yenile(t + 6.0 * 3600.0 + 1.0).unwrap(), Durum::Yenilendi);
}

#[test]
fn fabrika_siler() {
    let (s, _) = Sahne::hazir(90);
    sil(&s.y).unwrap();
    assert!(!s.y.dizin.exists() && s.dnsmasq().is_empty() && etkin(&s.y).is_none());
    sil(&s.y).unwrap(); // sertifikasız cihazda da
}

#[test]
fn paket_dosyalari() {
    let conf = include_str!("../deploy/debian/etc/dnsmasq.d/wificorrect.conf");
    assert!(conf.lines().any(|l| l == "conf-file=/etc/wificorrect/giris-adi.conf"));
    let gece = include_str!("../deploy/debian/etc/systemd/system/wificorrect-gece.service");
    assert!(gece.lines().any(|l| l == "ExecStart=-/usr/local/bin/wificorrect ctl sertifika"));
}
