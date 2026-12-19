# Portal HTTPS — uygulama planı (1/2)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Misafir giriş sayfası, cihaza özel adla ve Let's Encrypt sertifikasıyla HTTPS açılsın; sertifika yokken bugünkü http sayfa çalışsın.

**Architecture:** Cihaz anahtarını ve CSR'sini üretir, `/api/sertifika` ile merkeze verir. Merkez CSR'yi dosyaya koyar; ayrı bir
systemd işi certbot ile HTTP-01 doğrulamasını yapar (genel `*.giris.wificorrect.com` sunucuya çözülür). Cihazda dnsmasq aynı adı
kendisine çözer, portal 443'te ikinci bir dinleyici açar.

**Tech Stack:** Rust (tiny_http `ssl-rustls`, cihazda var), openssl komutu, certbot (sunucuya yeni), Caddy 2.6.2, dnsmasq, nftables.

**Spec:** `docs/superpowers/specs/2026-12-19-misafir-uyeligi-design.md` "HTTPS" ve "Geçiş" bölümleri.

**Neden önce bu:** En belirsiz kısım telefonların kendiliğinden açılan giriş penceresinin http → https geçişidir. Üyelik
(`2026-12-19-misafir-uyeligi.md`) yazılmadan canlıda denenir. Bu plan tek başına yayımlanabilir.

## Global Constraints
- Dal `misafir-uyeligi`. Testler cihazda: `bash scripts/test-merkez.sh wificorrect [süzgeç]`, `bash scripts/test.sh wificorrect [süzgeç]`.
  **Aynı anda iki tane çalıştırılmaz.** Testler gerçek Let's Encrypt'e, certbot'a ya da sisteme dokunmaz.
- Ad: `<16 küçük harf/rakam>.giris.wificorrect.com`, rastgele; işletme adı geçmez. Bir cihazın adı değişmez.
- Özel anahtar cihazdan çıkmaz: PKCS#8, `/etc/wificorrect/sertifika/` (700), dosyalar 600.
- HTTPS portu 443, yalnızca `br-hotspot`tan. http portu `main.portal_port` (8080) kalır. `/servis` her zaman http.
- Yenileme: sürenin üçte biri kalınca. Uyarılar: kalan < 20 gün `uyari`, < 7 gün `kritik` (SMS).
- Merkezde yeni tablo ve alanlar eklenir, var olan sütun değişmez. Yeni merkez testleri `Kayit::altinsiz("üyelik: yeni özellik")`.
- Kod tanımlayıcıları ve metinler mevcut kod gibi Türkçe. Sır ve canlı adres repoya girmez.

## Review Focus
- Cihaz saati yanlışken (RTC pili bitik) geçerli sertifika "süresi dolmuş" sanılmamalı (Task 3 testi).
- Yenileme sırasında yarım yazılmış sertifika/anahtar çifti portalı düşürmemeli; eski çift kalmalı (Task 3 testi).
- Telefonda önceden açık kalan http form, HTTPS açıldıktan sonra gönderilirse hata yerine https giriş sayfasına gitmeli (Task 4 testi).
- 443'e TLS yerine çöp bağlantılar gelirse ya da istemci el sıkışmada susarsa http portal çalışmaya devam etmeli (Task 4 testi).
- Let's Encrypt ret verirse cihaz her 5 dakikada yeniden istememeli (Task 1 ve 2 testleri).

---

### Task 1: Merkez — cihaz adı ve `/api/sertifika`

**Files:**
- Create: `merkez/src/sertifika.rs`, `merkez/src/sertifika_testler.rs`
- Modify: `merkez/src/veri.rs` (SEMA, SUTUNLAR, yeni işlevler), `merkez/src/api.rs` (UCLAR, `isle`), `merkez/src/main.rs` (`mod`)

**Interfaces:**
- Produces:
  - Tablo `sertifika(cihaz INTEGER PRIMARY KEY REFERENCES cihaz(id), ad TEXT NOT NULL UNIQUE, istek REAL NOT NULL DEFAULT 0)`
  - `Veri::sertifika_adi(&self, cid: i64) -> Sonuc<String>` (yoksa üretip saklar), `Veri::sertifika_istendi(&self, cid: i64, simdi: f64) -> Sonuc<bool>` (son istekten 6 saat geçmediyse `false`)
  - `sertifika::csr_adi(csr_pem: &str) -> Option<String>`: imzası geçerli, konu `CN=<ad>` ve SAN tam olarak tek `DNS:<ad>` ise ad
  - `sertifika::Yollar { istek, sonuc, webroot }` (`/var/lib/wificorrect/sertifika/{istek,sonuc,webroot}`); `Api.sertifika_yollari: Yollar`
  - Uç: gövde `{cihaz_anahtari}` → `{"sonuc":"ad","ad":…}`; gövde `{cihaz_anahtari, csr}` → `{"sonuc":"tamam","zincir":…}` ·
    `{"sonuc":"bekliyor"}` · `{"sonuc":"hata","kod":"red"}`

- [ ] **Step 1: Testleri yaz** (`sertifika_testler.rs`; CSR'ler testte `openssl` ile geçici dizinde üretilir)
  - `ad_sabit_ve_rastgele`: aynı cihaz iki kez sorar → aynı ad, `^[a-z0-9]{16}\.giris\.wificorrect\.com$`; ikinci cihaz → farklı ad.
  - `csr_yalniz_kendi_adina`: başka cihazın adı, iki SAN'lı CSR, joker `*.giris.wificorrect.com`, bozuk metin → 400 ve istek dizini boş.
  - `istek_dosyasi_ve_bekliyor`: doğru CSR → `bekliyor`, `<istek>/<ad>.csr` var; hemen ikinci çağrı → `bekliyor`, dosya zamanı değişmez.
  - `sonuc_hazirsa_zincir`: `<sonuc>/<ad>.pem` **aynı CSR'nin ortak anahtarıyla** varsa `tamam`; başka anahtarlıysa `bekliyor`.
  - `red_alti_saat`: `<sonuc>/<ad>.hata` varken → `hata/red`, 6 saat içinde yeni istek dosyası yok; 6 saat sonra var.
  - `yetkisiz`: bilinmeyen anahtar ve askıdaki işletme, `sms` ucuyla aynı cevap.
- [ ] **Step 2:** `bash scripts/test-merkez.sh wificorrect sertifika` → FAIL (modül yok).
- [ ] **Step 3: Uygula.** CSR `openssl req -verify -noout -subject -text` ile denetlenir (stdin, kabuksuz). GOVDE_SINIRI 4096 bir EC P-256
  CSR'sine yeter. Dosyalar `.tmp` + `rename` ile yazılır. Ad `rastgele` modülünden.
- [ ] **Step 4:** Aynı komut → PASS; sonra süzgeçsiz tam koşu → 0 failed.
- [ ] **Step 5:** Commit `merkez: cihaz giris adi ve sertifika ucu`.

### Task 2: Sunucu — certbot işi, Caddy ve kurulum

**Files:**
- Modify: `merkez/src/sertifika.rs` (`calistir`), `merkez/src/main.rs` (`sertifika` alt komutu), `scripts/sunucu/merkez/Caddyfile`,
  `scripts/sunucu/merkez/wc-merkez.service` (ReadWritePaths), `scripts/sunucu/merkez/kur.sh`
- Create: `scripts/sunucu/merkez/wc-sertifika.path`, `scripts/sunucu/merkez/wc-sertifika.service`
- Test: `merkez/src/sertifika_testler.rs`, `merkez/src/kurulum_testler.rs`

**Interfaces:**
- Consumes: Task 1 `sertifika::Yollar`.
- Produces: `sertifika::calistir(y: &Yollar, komut: &dyn Fn(&[&str]) -> Option<i32>) -> i32`

- [ ] **Step 1: Testleri yaz**
  - `certbot_komutu`: bir istek → komut tam olarak `certbot certonly --non-interactive --agree-tos --register-unsafely-without-email
    --webroot -w <webroot> --csr <istek>/<ad>.csr --fullchain-path <geçici>/zincir.pem --cert-path … --chain-path …
    --config-dir/--work-dir/--logs-dir <sertifika>/certbot`; başarıda `<sonuc>/<ad>.pem` oluşur, istek silinir.
  - `certbot_hatasi`: çıkış 1 → `<ad>.hata` oluşur, eski `<ad>.pem` kalır, istek silinir, sonraki istek işlenir.
  - `cop_dosya`: adı kalıba uymayan istek dosyası silinir, komut çalışmaz.
  - `kurulum_testler`: `kur.sh` iki yeni birimi kurar ve `.path`i açar; Caddyfile'da `http://*.giris.wificorrect.com` bloğu yalnızca
    `/.well-known/acme-challenge/*` yolunu webroot'tan sunar, gerisi 404.
- [ ] **Step 2:** `bash scripts/test-merkez.sh wificorrect sertifika` → FAIL.
- [ ] **Step 3: Uygula.** `wc-sertifika.service`: `User=wcpanel`, oneshot, `TimeoutStartSec=10min`, yalnızca sertifika dizinine yazar.
  Webroot Caddy'nin okuyabileceği izinde (755), `istek`/`sonuc` 700. `kur.sh` certbot yoksa `apt-get install -y certbot` çalıştırır ve
  kurulum başarısızsa hiçbir şeyi değiştirmeden durur. Paketle gelen `certbot.timer` kapatılır (yenilemeyi cihaz ister).
- [ ] **Step 4:** Tam merkez koşusu → 0 failed; `@release` → çıkış 0. Altın kayıtla sabitlenmiş kurulum testleri değişirse fark yalnızca
  eklenen birimlerdir ve gerekçesiyle `altinsiz` yapılır.
- [ ] **Step 5:** Commit `merkez: sertifika isi, caddy dogrulama blogu`.

### Task 3: Cihaz — anahtar, CSR, sertifika alma ve yenileme

**Files:**
- Create: `src/sertifika.rs`
- Modify: `src/main.rs`, `src/ctl.rs` (`sertifika` komutu; `saglik` sonunda çağrı), `src/fabrika.rs` (silme), `paket/postinst`,
  `scripts/paket.sh`, `scripts/paket-test.sh`, `deploy/debian/etc/dnsmasq.d/wificorrect.conf`,
  `deploy/debian/etc/systemd/system/wificorrect-gece.service`

**Interfaces:**
- Produces:
  - `sertifika::Yollar { dizin, dnsmasq }` (`/etc/wificorrect/sertifika`, `/etc/wificorrect/giris-adi.conf`), `Yollar::sistem()`
  - `sertifika::Etkin { ad: String, zincir: Vec<u8>, anahtar: Vec<u8> }`, `sertifika::etkin(y: &Yollar) -> Option<Etkin>` (çift uyuşmuyorsa `None`)
  - `sertifika::kalan_gun(y: &Yollar, now: f64) -> Option<i64>`
  - `sertifika::yenile(y: &Yollar, m: &Merkez, http: &Http, now: f64, komut: &Runner) -> Result<Durum, String>`,
    `enum Durum { Gerekmez, Bekliyor, Yenilendi, Red }`

- [ ] **Step 1: Testleri yaz** (sahte `Http`, sertifikalar testte `openssl` ile)
  - `ilk_alma`: ad → CSR → `Bekliyor`; sonraki çağrı `tamam` → `Yenilendi`. Anahtar 600 ve `BEGIN PRIVATE KEY`; hiçbir istek gövdesinde
    `PRIVATE` geçmez; dnsmasq dosyası tam olarak `address=/<ad>/10.50.0.1\n` ve dnsmasq yeniden başlatılır.
  - `ucte_bir_kalinca`: 90 günlük sertifikada 31 gün kala `Gerekmez`, 29 gün kala istek gider.
  - `uyusmayan_cift`: gelen zincir bekleyen anahtara uymuyorsa hata döner, eski çift ve `etkin` aynı kalır.
  - `yarim_yazma`: yeni çift kendi klasörüne (`<dizin>/<zaman>/`) yazılır, `etkin` bağı en son ve atomik değişir; yarım klasör `etkin`i bozmaz.
  - `saat_dogrulanmadi`: `saat::hazir` hata verirken `etkin` çifti döndürür ve yenileme istenmez.
  - `ad_degisti`: cihaz başka işletmeye bağlanınca merkez yeni ad verir → eski sertifika bırakılır, yeni ad için CSR gider.
  - `red_beklemesi`: `Red` sonrası 6 saat istek gitmez.
  - `fabrika_siler`: fabrika ayarı dizini ve dnsmasq satırını temizler.
- [ ] **Step 2:** `bash scripts/test.sh wificorrect sertifika` → FAIL.
- [ ] **Step 3: Uygula.** Anahtar EC P-256 (`openssl genpkey`), CSR `openssl req -new -subj /CN=<ad> -addext subjectAltName=DNS:<ad>`. İlk
  sertifika yokken `ctl saglik` her turda `yenile` çağırır; sertifika varken yalnızca gece işi. Gece `Yenilendi` ise portal yeniden
  başlatılır; ilk alışta başlatılmaz (Task 4 kendisi açar). `postinst` `giris-adi.conf` yoksa boş oluşturur (yoksa dnsmasq açılmaz);
  dosya pakette yer almaz.
- [ ] **Step 4:** Aynı komut → PASS. `bash scripts/paket-test.sh` CI'da koşar; yeni dosya denetimi eklenir.
- [ ] **Step 5:** Commit `cihaz: giris sertifikasi alma ve yenileme`.

### Task 4: Portal — ikinci dinleyici ve yönlendirme

**Files:**
- Modify: `src/portal.rs` (`Portal`, `handle`, `respond`, `run`, `render`), `deploy/debian/etc/wificorrect/guvenlik.nft`

**Interfaces:**
- Consumes: `sertifika::etkin`.
- Produces: `Portal.https: RwLock<Option<String>>` (ad); `Portal::taban(&self) -> String` (`https://<ad>` ya da `http://<host>`);
  `Portal::http_taban(&self) -> String`; `handle(p, per_ip, req, guvenli: bool)`. `base_url` alanı kalkar. Plan 2 `guvenli` ve `taban`ı kullanır.

- [ ] **Step 1: Testleri yaz**
  - `https_yokken_bugunku_gibi`: `taban` http; mevcut bütün portal testleri değişmeden geçer.
  - `https_varken_http_yonlenir`: yabancı host ve `GET /`, `/misafir` http'den → 302 `https://<ad>/…`, `dst` ve `dil` korunur.
  - `eski_http_form`: http'den `POST /kod-gonder` → 302 `https://<ad>/`, SMS gitmez.
  - `servis_httpde`: `/servis` http'de açılır; https'ten istenirse http adresine yönlenir.
  - `https_host`: https'te `Host: <ad>` kabul, başka host → 302 `https://<ad>/`; formların `action`ı ve CSP `form-action` https.
  - `bozuk_baglantilar`: gerçek soket testi; 20 sessiz ve 20 çöp TCP bağlantısı açıkken http `GET /` 2 sn içinde 200.
  - `sertifika_sonradan`: portal sertifikasız başlar, `etkin` belirince en çok 60 sn'lik yoklamada https açılır, http'de bekleyen SMS kodu
    https'te doğrulanabilir (bekleyenler ortak).
  - `guvenlik_duvari`: `br-hotspot` satırı `tcp dport { 53, 443, 8080 }`; WAN satırlarında 443 yok.
- [ ] **Step 2:** `bash scripts/test.sh wificorrect portal` → FAIL.
- [ ] **Step 3: Uygula.** HTTPS kendi `tiny_http::Server::https` örneği ve kendi 8 işçisiyle `router_ip:443`'te; http işçileriyle iş parçacığı
  paylaşmaz. Dinleyici açılamazsa günlüğe yazılır, http sürer.
- [ ] **Step 4:** Süzgeçsiz tam cihaz koşusu → 0 failed.
- [ ] **Step 5:** Commit `portal: https dinleyici ve yonlendirme`.

### Task 5: Sağlık raporu ve uyarı

**Files:** Modify: `src/saglik.rs`, `merkez/src/api.rs` (`saglik_temizle`), `merkez/src/saglik.rs` (`sorunlar`); testleri.

**Interfaces:** Rapor alanı `sertifika_gun: i64 | null` (isteğe bağlı; bozuksa yalnızca alan atılır).

- [ ] **Step 1: Testleri yaz**
  - Cihaz: sertifika yokken `null`, varken kalan gün.
  - Merkez `sertifika_uyarisi`: 25 → yok; 19 → `("sertifika_bitiyor", "Giriş sertifikası 19 gün sonra bitiyor", "uyari")`; 6 → aynı tür,
    `kritik`; -1 → `"Giriş sertifikasının süresi doldu"`, `kritik`; alan yok/null → yok; `"x"` → rapor kabul, alan atılır.
- [ ] **Step 2:** İki süzgeçli koşu sırayla → FAIL.
- [ ] **Step 3: Uygula.** Açık sorun `uyari`dan `kritik`e geçince SMS gitmesi mevcut motorda yoksa tür adı kritikte `sertifika_bitti` olur.
- [ ] **Step 4:** İki tam koşu sırayla → 0 failed.
- [ ] **Step 5:** Commit `saglik: giris sertifikasi uyarisi`.

### Task 6: Canlı deneme (Göztepe)

- [ ] **Step 1:** Kullanıcı guzelhosting'de `*.giris` A kaydını sunucunun genel adresine ekler. Denetim: rastgele bir alt ad genel DNS'te o adrese çözülür.
- [ ] **Step 2:** PR; CI yeşil; birleştirme kullanıcı onayıyla. Merkez kurulumunu kullanıcı çalıştırır (`merkez-kur.sh`).
- [ ] **Step 3:** Cihaz sürümü test kanalına; "Şimdi güncelle"ye kullanıcı basar.
- [ ] **Step 4:** Denetim: cihazda `ctl sertifika` geçerli; misafir ağından `curl https://<ad>/` sertifika hatasız 200; `/servis` http'de.
- [ ] **Step 5:** Kullanıcı iPhone ve Android'le bağlanır: giriş penceresi kendiliğinden açılıyor, uyarısız https'e geçiyor, gerçek SMS ile
  (kullanıcı onayıyla) giriş tamamlanıyor, pencere kapanıyor. **Biri başarısızsa plan 2'nin cihaz kısmına geçilmez**, tasarıma dönülür.
- [ ] **Step 6:** `docs/DEVAM.md` ve `docs/KURULUM_GUNLUGU.md` güncellenir.
