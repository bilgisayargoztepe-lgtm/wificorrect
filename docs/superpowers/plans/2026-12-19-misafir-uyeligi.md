# Misafir üyeliği — uygulama planı (2/2)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Misafir, işletmeye özel üyelikle (telefon + parola + SMS) girsin; sonraki gelişlerinde aynı üye kalsın; işletme üyeleri görüp silebilsin.

**Architecture:** Üyeler merkezde `uye` tablosunda (birincil anahtar işletme + telefon). Cihaz portalı formları gösterir, SMS kodunu bugünkü
gibi doğrular, üyelik kararını merkeze bırakır. Üyelik akışı yeni `src/portal/uyelik.rs` modülünde; oturum açma (`open_session`) değişmez.

**Tech Stack:** Rust (cihaz `src/`, merkez `merkez/`), SQLite (rusqlite), PBKDF2 (`guvenlik.rs`).

**Spec:** `docs/superpowers/specs/2026-12-19-misafir-uyeligi-design.md`. **Ön koşul:** `2026-12-19-portal-https.md` canlıda kabul edildi
(Task 1–3 ondan bağımsız başlayabilir).

## Global Constraints
- Test ve dal kuralları plan 1'deki gibi; cihazda aynı anda tek koşu. Testlerde gerçek SMS yok.
- Kodda kişi = `uye`. `musteri`/`uyelik` işletme anlamında kalır.
- İşletme numarası istekten okunmaz, `cihaz_anahtari`ndan bulunur.
- Parola 8–128 **karakter**, kırpılmaz ve değiştirilmez; denetim, günlük, hata metni, `Debug` ve panelde asla görünmez.
- Numaranın üye olduğu yalnızca SMS kodu doğrulandıktan sonra söylenir.
- Yanlış parola kilidi: işletme + numara başına 15 dakikada 5; portalda MAC başına 15 dakikada 10. Üye olmayan numara aynı sayılır.
- Üye uçları cihaz başına dakikada 60 istek. 730 gün giriş yapmayan üye silinir.
- 5651 dosyalarının biçimi ve içeriği değişmez; üye silmek onlara dokunmaz. Misafir kodu girişi değişmez.
- Formlar yalnızca https'te işlenir (`handle`in `guvenli` değeri). JavaScript yok. Her metin `dil.rs`de TR ve EN.

## Review Focus
- 128 karakterlik Türkçe/emoji parola ve uzun `dst` bugünkü 4096 baytlık form sınırını aşar; sayfa 413 vermemeli (Task 4 testi).
- Kod doğrulandıktan sonra sayfa yenilenirse ya da düğmeye iki kez basılırsa "kod yok" değil bağlandı sayfası gelmeli (Task 4 testi).
- `0533…`, `533…`, `+90 533…` aynı üyeyi bulmalı (Task 5 testi).
- Üye, girişin ortasında panelden silinirse oturum açılmamalı, kişi üye olmaya yönlenmeli (Task 5 testi).
- Aynı numara iki telefondan aynı anda üye olursa tek üyelik oluşmalı, ikincisi `zaten` almalı (Task 1 testi).

---

### Task 1: Merkez — `uye` tablosu ve işlevleri

**Files:**
- Create: `merkez/src/uye.rs`, `merkez/src/uye_testler.rs`
- Modify: `merkez/src/veri.rs` (SEMA, SUTUNLAR), `merkez/src/main.rs`

**Interfaces:**
- Produces (`impl Veri`, `uye.rs` içinde):
  - `struct Uye { telefon, ad, soyad, olusturma, son_giris: String }` (parola alanı yok)
  - `enum Kayit { Yeni, Zaten(Uye) }`
  - `uye_kaydet(&self, musteri: i64, tel: &str, ad: &str, soyad: &str, parola: &str, onay_metin: &str) -> Sonuc<Kayit>`
  - `uye_parola_dogru(&self, musteri: i64, tel: &str, parola: &str) -> Sonuc<bool>` (yoksa `bos_dogrulama` ve `false`)
  - `uye_giris(&self, musteri: i64, tel: &str) -> Sonuc<Option<Uye>>` (`son_giris` yazar)
  - `uye_parola_koy(&self, musteri: i64, tel: &str, parola: &str) -> Sonuc<Option<Uye>>` (`son_giris` de yazar)
  - `uyeler(&self, musteri: i64, ara: &str, sayfa: i64) -> Sonuc<(Vec<Uye>, i64)>` (sayfa başına 50, son giriş yeni önce)
  - `uye_sil(&self, musteri: i64, tel: &str) -> Sonuc<bool>`, `uye_sayisi(&self, musteri: i64) -> Sonuc<i64>`,
    `uye_eskileri_sil(&self) -> Sonuc<usize>`

- [ ] **Step 1: Testleri yaz**
  - `isletmeye_ozel`: aynı numara A ve B'de ayrı `Yeni`; A'nın parolası B'de `false`; A'dan silmek B'yi bırakır; `uyeler(A)` B'yi içermez.
  - `zaten_degistirmez`: ikinci kayıt farklı ad ve parolayla → `Zaten(ilk ad)`, eski parola doğru, yenisi yanlış.
  - `ayni_anda_kayit`: iki iş parçacığı → bir `Yeni`, bir `Zaten`, sayı 1.
  - `parola_ozeti`: veritabanı dosyasının baytlarında düz parola geçmez; iki üyenin aynı parolası farklı özet.
  - `eskiler_silinir`: 729 gün kalır, 731 gün silinir.
  - `arama`: ad, soyad ya da numaranın parçasıyla, `%` ve `_` düz karakter sayılarak.
- [ ] **Step 2:** `bash scripts/test-merkez.sh wificorrect uye` → FAIL.
- [ ] **Step 3: Uygula.** Şema spec'teki `uye` tablosu. `uye_kaydet` tek `INSERT … ON CONFLICT DO NOTHING` ile karar verir; özet kilit dışında hesaplanır.
- [ ] **Step 4:** PASS; tam koşu → 0 failed.
- [ ] **Step 5:** Commit `merkez: uye tablosu`.

### Task 2: Merkez — üye uçları

**Files:** Modify: `merkez/src/api.rs`; Test: `merkez/src/api_uye_testler.rs` (yeni)

**Interfaces:**
- Consumes: Task 1 işlevleri.
- Produces (POST, JSON, `cihaz_anahtari` zorunlu, hepsi HTTP 200 `sonuc`):
  - `/api/uye-giris {telefon, parola}` → `tamam` · `hatali` · `kilitli` + `dakika`
  - `/api/uye-tamam {amac:"kayit", telefon, ad, soyad, parola, onay_metin}` → `yeni`/`zaten` + `ad, soyad`
  - `/api/uye-tamam {amac:"giris", telefon}` → `tamam` + `ad, soyad` · `yok`
  - `/api/uye-tamam {amac:"parola", telefon, parola}` → `tamam` + `ad, soyad` · `yok`
  - `/api/uyeler {ara, sayfa}` → `tamam` + `uyeler[], toplam`; `/api/uye-sil {telefon}` → `silindi` · `yok`

- [ ] **Step 1: Testleri yaz**
  - `giris_ayni_cevap`: yanlış parola ve olmayan numara bayt bayt aynı gövde.
  - `kilit`: 5 yanlıştan sonra doğru parola da `kilitli`; üye olmayan numarada aynı; `amac=parola` kilidi kaldırır; 15 dk sonra açılır;
    A'daki kilit B'yi etkilemez.
  - `baska_isletme`: B'nin anahtarıyla A'nın üyesi `hatali`/`yok`; gövdeye konan `musteri` alanı yok sayılır.
  - `yetki`: bilinmeyen anahtar, serbest cihaz, askıdaki işletme → `sms` ucuyla aynı ret.
  - `sinirlar`: parola 7 ve 129 karakter, ad 0 ya da 41 karakter, harfli telefon → 400. Dakikada 61. istek 429; IP başına 20 sınırı üye uçlarını kesmez.
  - `parola_sizmaz`: akıştan sonra `hareket` tablosunda ve cevaplarda parola ve özet geçmez.
- [ ] **Step 2:** `bash scripts/test-merkez.sh wificorrect uye` → FAIL.
- [ ] **Step 3: Uygula.** Kilit için ayrı `HashMap` sayaç: anahtar `(musteri, telefon)`, deneme doğrulamadan önce sayılır (mevcut `GirisKilidi` IP
  de saydığı için kullanılmaz: bütün kafe tek IP'dir).
- [ ] **Step 4:** Tam koşu → 0 failed; `@release` → çıkış 0.
- [ ] **Step 5:** Commit `merkez: uye uclari`.

### Task 3: Merkez — gece silme ve yönetimde üye sayısı

**Files:** Modify: `merkez/src/saglik.rs` (tur), `merkez/src/yonetim.rs` (`musteri_sayfasi`); testleri.

- [ ] **Step 1: Testleri yaz** — `uye_temizligi_gunde_bir`: aynı gün iki tur → bir kez çalışır (`gunluk_bayrak("uye_temizlik", gün)`);
  `yonetim_yalniz_sayi`: müşteri sayfasında "Üye sayısı: 2" var, üyelerin adı ve telefonu yok.
- [ ] **Step 2:** FAIL gör. **Step 3:** Uygula. **Step 4:** Tam koşu → 0 failed. **Step 5:** Commit `merkez: uye temizligi ve sayisi`.

### Task 4: Cihaz — üyelik modülü ve "Üye ol"

**Files:**
- Create: `src/uye.rs` (merkez istemcisi, parola kuralı), `src/portal/uyelik.rs`, `src/sablon/uye_giris.html`, `src/sablon/uye_ol.html`,
  `src/sablon/uye_bitti.html`, `src/sablon/uye_tekrar.html`
- Modify: `src/portal.rs` (`Pending`, `verify`, `handle`, `home_dil`, form sınırı), `src/sablon/_sayfa.html` (sekme stili), `src/dil.rs`

**Interfaces:**
- Consumes: Task 2 uçları; plan 1 `guvenli`, `taban`.
- Produces:
  - `uye::parola_sorunu(parola: &str, tel: &str) -> Option<&'static str>` (dil anahtarı: `parola_kisa`, `parola_uzun`, `parola_kolay`)
  - `uye::Parola(String)`: `Debug` → `"***"`
  - `enum uye::Amac { Kayit { ad, soyad: String, parola: Parola }, Giris, Yenileme }`
  - `trait uye::Merkez`: `giris(tel, &Parola) -> Result<GirisSonuc, String>`, `tamam(tel, TamamIstek) -> Result<TamamSonuc, String>`; testte sahte
  - `Portal.uye: Box<dyn uye::Merkez + Send + Sync>`; `Pending.amac: Option<Amac>` (`None` = eski akış)
  - `struct Dogrulanmis { telefon, amac, dst, bitis: f64 }`, `Portal.dogrulanmis: Mutex<HashMap<String /*mac*/, Dogrulanmis>>`, ömür 600 sn
  - `Portal::kip(&self) -> Kip`, `enum Kip { Eski, Uyelik, Hazirlaniyor }`: `<state_root>/uyelik-acildi` yoksa ve https yoksa `Eski`; https
    varsa `Uyelik` (dosyayı yazar); dosya var https yoksa `Hazirlaniyor`
  - `Portal::uyelik_tamamla(&self, ip, mac, d) -> Page`: `Dogrulanmis`i merkeze iletir, dönen ad ve soyadla `open_session` çağırır

- [ ] **Step 1: Testleri yaz** (`src/portal/uyelik.rs` test modülü, `portal.rs`teki `setup` ile)
  - `parola_kurali`: `1234567` kısa; 129 karakter uzun; `12345678`, `aaaaaaaa`, `password`, kişinin numarası (`0533…`, `533…`, `90533…`) kolay;
    `ışıklıev` (8 karakter) ve baştaki boşluklu parola kabul, merkeze aynen gider.
  - `uye_ol_akisi`: form → SMS → kod → merkeze `kayit` → oturum açık, `OTURUM_BASLA` ve index.csv bugünkü biçimde, sayfa "Üyeliğiniz açıldı".
  - `zaten_uye`: merkez `zaten` (Ayşe Yılmaz) derken formda "Ali Veli" → oturum Ayşe Yılmaz adıyla, sayfa "Bu numarayla zaten üyesiniz";
    **koddan önceki** sayfada bu yazı yok.
  - `form_hatalari`: parolalar farklı / kısa / onay yok → SMS gitmez, ad ve telefon korunur, parola alanları boş gelir.
  - `merkez_kesilirse`: koddan sonra merkez hata → "Yeniden dene"; `POST /uye-tamam` merkez dönünce ikinci SMS olmadan bağlar; 601 sn sonra bağlamaz.
  - `cift_gonderim`: başarıdan sonra aynı `POST /dogrula` → başarı sayfası, ikinci oturum satırı yok.
  - `uzun_form`: 128 emoji parola (iki kez) + 2048 baytlık `dst` → 413 değil. Sınır 16384 bayt.
  - `kipler`: üç durum; `Hazirlaniyor` "Giriş hizmeti hazırlanıyor" der, SMS göndermez. `http_parola_islenmez`: `guvenli=false` `POST /uye-ol` →
    https'e yönlenir, merkez ve SMS çağrılmaz.
  - `parola_hicbir_yerde`: akıştan sonra `5651/` ve `state/` altındaki dosyalarda ve `format!("{:?}", pending)`de parola yok.
  - `misafir_kodu_degismez`: mevcut misafir testleri `Kip::Uyelik`te de geçer; düğmesi üye girişi sayfasında görünür.
- [ ] **Step 2:** `bash scripts/test.sh wificorrect uyelik` → FAIL.
- [ ] **Step 3: Uygula.** Sayfa görünümü onaylı taslak B: `Desktop\Yeni klasör (5)\uyelik-taslak\index.html`, repo dışında (sekme, alan ve düğme metinleri oradan). `onay_metin` = gösterilen
  rıza + sözleşme metninin sha256'sı. Yollar: `GET/POST /uye-ol`, `POST /uye-tamam`. Denetim `UYE_KAYIT` (ek: `yeni` ya da `zaten`).
- [ ] **Step 4:** PASS; tam koşu → 0 failed.
- [ ] **Step 5:** Commit `portal: uye ol`.

### Task 5: Cihaz — "Üye girişi"

**Files:** Modify: `src/portal/uyelik.rs`, `src/portal.rs` (`/` ve `POST /uye-giris`), `src/dil.rs`

- [ ] **Step 1: Testleri yaz**
  - `giris_akisi`: doğru parola → bir SMS → kod → "Tekrar hoş geldiniz, Ayşe"; `sozlesme`/`riza` yeniden sorulmaz.
  - `yanlis_parola_sms_yok`: merkez `hatali` → "Numara veya parola hatalı.", SMS sayısı 0, `UYE_PAROLA_HATALI`; telefon korunur, parola boş.
  - `telefon_yazimlari`: `0533…`, `533…`, `+90 533…` merkeze aynı `90533…`.
  - `kilitli`: merkez `kilitli, 12` → "12 dakika sonra"; sayfada "Parolamı unuttum" bağlantısı. MAC başına 11. deneme merkeze gitmez.
  - `arada_silindi`: kod sonrası merkez `yok` → oturum yok, numarası doğrulanmış üye ol formu (Task 6'daki `tamamla` sayfası).
  - `iki_cihaz_tek_uye`: iki MAC aynı numara → iki oturum, index.csv'de tek satır; cihaz sınırı bugünkü gibi en eskiyi kapatır.
  - `tekrar_gonder`: kodu yeniden isterken parola yeniden sorulmaz, merkeze ikinci `uye-giris` gitmez.
  - `merkez_yok`: `uye-giris` ağ hatası → "Üyelik hizmetine ulaşılamıyor", deneme sayılmaz.
- [ ] **Step 2:** FAIL gör. **Step 3:** Uygula. **Step 4:** Tam koşu → 0 failed. **Step 5:** Commit `portal: uye girisi`.

### Task 6: Cihaz — "Parolamı unuttum" ve doğrulanmış numarayla üye olma

**Files:** Create: `src/sablon/parola_unuttum.html`, `src/sablon/yeni_parola.html`; Modify: `src/portal/uyelik.rs`, `src/portal.rs`, `src/dil.rs`

**Interfaces:** Yollar `GET/POST /parola-unuttum`, `POST /yeni-parola`, `POST /uye-ol-tamamla`. `Dogrulanmis` (Task 4) kullanılır; telefon **formdan
okunmaz**, yalnızca `Dogrulanmis`ten gelir.

- [ ] **Step 1: Testleri yaz**
  - `yenileme`: numara → SMS → kod → yeni parola → merkeze `parola` → oturum açık; toplam SMS 1; `UYE_PAROLA_YENI`.
  - `kodsuz_yenileme_yok`: `Dogrulanmis` olmadan `POST /yeni-parola` → merkez çağrılmaz, baştan başlatılır; forma eklenen başka `telefon` yok sayılır;
    başka MAC'in doğrulaması kullanılamaz.
  - `uye_degilse`: merkez `yok` → "Bu numarayla üyelik bulunamadı", ad/soyad/parola/onay formu; gönderince `kayit`, ikinci SMS yok.
  - `kodtan_once_sizmaz`: üye olan ve olmayan numarada kod sayfası aynı.
  - `zayif_parola`: hata gösterilir, doğrulama harcanmaz.
- [ ] **Step 2:** FAIL gör. **Step 3:** Uygula. **Step 4:** Tam koşu → 0 failed. **Step 5:** Commit `portal: parola yenileme`.

### Task 7: Cihaz paneli — Üyeler

**Files:** Create: `src/panel/uye_sayfasi.rs`; Modify: `src/panel.rs` (BOLUMLER: `("/kayitlar", "/uyeler", "uyeler", "Üyeler", false)`, yönlendirme,
kişisel veri listesi), `src/uye.rs` (`uyeler(ara, sayfa)`, `sil(tel)`)

- [ ] **Step 1: Testleri yaz**
  - `liste`: ad soyad, maskeli telefon, üyelik tarihi, son giriş, bağlı rozeti, toplam; tam numara ve "parola" sözcüğü sayfada yok; ad kaçışlanır.
  - `gerekce`: `/kullanicilar` sayfasının gerekçe ve denetim kuralı aynen.
  - `sil_onayli`: onaysız ya da CSRF'siz POST silmez. Onaylı → merkez `uye-sil`, o numaranın bütün oturumları `neden=uye_silindi` ile kapanır,
    başka üyeninki kalır, `UYE_SIL` denetimde, `5651/gunluk` altındaki **geçmiş gün** dosyaları bayt bayt aynı.
  - `merkez_hatasi`: silme isteği başarısızsa oturumlar açık kalır, hata gösterilir; liste alınamazsa "Üyelik hizmetine ulaşılamıyor".
- [ ] **Step 2:** `bash scripts/test.sh wificorrect uye` → FAIL.
- [ ] **Step 3: Uygula.** Silinecek üye formda numarayla değil, `/kullanici`daki gibi anahtarlı özetle (`k`) taşınır. Not metni spec'teki cümle.
- [ ] **Step 4:** Tam koşu → 0 failed. **Step 5:** Commit `panel: uyeler`.

### Task 8: Metinler, yayın ve canlı kabul

- [ ] **Step 1:** `src/sablon/aydinlatma.txt` ve İngilizcesi için üyelik eki taslağı yazılır (merkezde saklama, 730 gün, silme talebi). Taslak
  kullanıcıya verilir; **avukat onayı gelmeden** üyelik müşteri kanalına çıkmaz (Göztepe test kanalı sayılmaz).
- [ ] **Step 2:** `docs/DEVAM.md`, `docs/KURULUM_GUNLUGU.md`; `Cargo.toml` sürümü artar.
- [ ] **Step 3:** PR, CI yeşil, kullanıcı onayıyla birleştirme. Merkezi kullanıcı kurar; **sonra** cihaz sürümü test kanalına, düğmeye kullanıcı basar.
- [ ] **Step 4:** Göztepe'de kullanıcıyla (gerçek SMS onayıyla): üye ol, çık/gir, ikinci cihaz, yanlış parola, parola yenileme, panelden silme,
  silinenin yeniden üye olması, EN sayfa. Denetim: o günün 5651 satırları tam.
- [ ] **Step 5:** Kullanıcıya bekleyen işler hatırlatılır (Python merkez temizliği, personel kodu, Göztepe PPPoE).
