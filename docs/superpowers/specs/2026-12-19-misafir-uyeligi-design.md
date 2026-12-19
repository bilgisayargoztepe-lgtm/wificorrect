# Misafir üyeliği (üye ol / üye girişi) — tasarım

Tarih: 2026-12-19 · Durum: **kullanıcı onayladı (2026-12-19)**. "*Benim kararım*" yazan yerler kullanıcının söylemediği,
tasarımda seçilen varsayılanlardır.

Adlandırma: kodda `musteri` ve `uyelik` **işletmeyi** ve onun aboneliğini anlatır. Bu belgedeki kişi **uye**'dir
(tablo `uye`, uçlar `/api/uye-*`).

## Neden

Bugün kişi telefon numarasıyla ayrılıyor ama hesabı yok. Oturumu biten ya da yeni cihazla gelen müşteri formu baştan
dolduruyor, adını farklı yazabiliyor ve işletmeye her ay yeni biri gibi görünüyor. Üyelikle kişi bir kez kaydolur,
sonra aynı üye olarak döner.

## Kullanıcının kararları

1. Giriş sayfasında **Üye girişi** ve **Üye ol** vardır. Düzen: üstte iki sekme, giriş formu hazır (taslak B).
2. Kullanıcı adı telefon numarasıdır. Parolayı üye belirler, **en az 8 karakter**.
3. Üye girişinde **parola ve SMS kodu** birlikte istenir. Üyelik kaldığı yerden sürer.
4. **Parolamı unuttum**: SMS koduyla yeni parola belirlenir, üyelik korunur.
5. Zaten üye olan numara "Üye ol"dan gelirse "zaten üyesiniz" denir, ikinci üyelik açılmaz.
6. Üyelik **işletmeye özeldir**: bir işletmenin üyesi başka bir WifiCorrect işletmesinde tanınmaz.
7. Aynı numaranın bütün cihazları tek üyedir.
8. Üye verisi **bizim sunucuda** (merkez) durur.
9. İşletme üyeleri listeler ve silebilir, **parolaları göremez**.
10. **Herkes üye olmak zorundadır**; üyeliksiz SMS girişi kalkar.
11. Üyelik sayfaları **HTTPS** ile açılır.

## Hedef dışı

- İşletmeler arası ortak üyelik, e-posta ya da sosyal hesapla giriş, kampanya SMS'i, sadakat puanı.
- Üyenin kendi hesap sayfası (ad, numara değiştirme).
- Parolasız ya da SMS'siz giriş.
- Otel ve yurttaki **misafir kodu** girişi değişmez, üyelik istemez. *Benim kararım.*

**Başarısızlık sayılır:** işletme A'nın üyesinin B'de görünmesi ya da girmesi; parolanın günlüğe, denetime ya da panele
düşmesi; üye silinince 5651 kaydının silinmesi; sayfadan bir numaranın üye olup olmadığının öğrenilebilmesi.

## Akışlar (portal, TR ve EN)

### Üye ol
Ad, soyad, ülke + telefon, parola (iki kez), açık rıza, sözleşme → SMS → kod doğru →
- **Yeni numara:** üyelik açılır, oturum açılır, "Üyeliğiniz açıldı".
- **Zaten üye:** oturum açılır, "Bu numarayla zaten üyesiniz, üyeliğiniz kaldığı yerden devam ediyor". Kayıtlı ad ve
  **eski parola değişmez**; sayfada parola yenileme bağlantısı vardır.

Numaranın üye olduğu **yalnızca kod doğrulandıktan sonra** söylenir.

### Üye girişi
Numara + parola → merkez parolayı denetler → doğruysa SMS → kod doğru → oturum, "Tekrar hoş geldiniz, {ad}".
- Yanlış parola ve üye olmayan numara **aynı** cevabı alır: "Numara veya parola hatalı." SMS gitmez.

### Parolamı unuttum
Numara → SMS → kod doğru → yeni parola (iki kez) → parola yenilenir, oturum açılır. İkinci SMS gitmez.
- Numara üye değilse kod yine gider. Kod doğrulanınca "Bu numarayla üyelik bulunamadı" denir ve ad, soyad, parola ve
  onaylar istenir; numara doğrulanmış olduğu için yeni SMS gerekmez. *Benim kararım.*

### Parola kuralı
8–128 karakter. Harf ya da sembol zorunluluğu yok. Kişinin kendi numarası ve çok kolay parolalar (`12345678`, tek
karakterin tekrarı, kısa bir yasak listesi) reddedilir. *Benim kararım.*

### Değişmeyenler
- Oturum süresi (`main.session_minutes`) ve cihaz sınırı (`main.max_devices_per_phone`, sınır aşılınca en eski cihaz
  kapanır) bugünkü gibi işler.
- Oturumu süren cihaz sayfa görmeden internete çıkar; IP değişimi SMS istemez.
- SMS sınırları (numara, cihaz, günlük tavan) üç akışta da geçerlidir.

## Merkez

### Veri
```
uye(
  musteri INTEGER NOT NULL REFERENCES musteri(numara),
  telefon TEXT NOT NULL,            -- 905…, bugünkü normalize biçim
  ad, soyad TEXT NOT NULL,
  tuz, ozet TEXT NOT NULL, yineleme INTEGER NOT NULL,
  olusturma, son_giris TEXT NOT NULL,
  onay_zamani TEXT NOT NULL,        -- rıza ve sözleşme
  onay_metin TEXT NOT NULL,         -- onaylanan metinlerin sha256'sı
  PRIMARY KEY (musteri, telefon))
```
Birincil anahtar işletmeyi içerir: aynı numara iki işletmede iki ayrı üyedir. İşletme numarası **hiçbir zaman** istekten
okunmaz, `cihaz_anahtari`ndan bulunur. Üyelik cihaza değil işletmeye bağlıdır; cihaz değişince üyeler kalır.

Parola `guvenlik::yeni_kayit` ile saklanır (tuzlu PBKDF2). Geri çevrilemez.

### Uçlar (hepsi `cihaz_anahtari` ister; `sms` ile aynı yetki denetimi: bağlı cihaz, hizmeti açık işletme)
| Uç | Gövde | Cevap |
|---|---|---|
| `/api/uye-giris` | telefon, parola | `tamam` · `hatali` · `kilitli` (kalan dakika) |
| `/api/uye-tamam` | amac (`kayit`/`giris`/`parola`), telefon, amaca göre ad, soyad, parola, onay | `yeni` · `zaten` · `tamam` (ad, soyad ile) · `yok` |
| `/api/uyeler` | arama, sayfa | liste (ad, soyad, telefon, oluşturma, son giriş), toplam |
| `/api/uye-sil` | telefon | `silindi` · `yok` |
| `/api/sertifika` | CSR | `tamam` (zincir) · `bekliyor` · `hata` |

- `/api/uye-tamam` yalnızca SMS kodu doğrulandıktan sonra çağrılır. NetGSM kodunu bugün cihaz üretip doğruladığı için
  merkez burada cihaza güvenir; bir cihaz yalnızca **kendi** işletmesinin üyelerini etkileyebilir.
- `uye-giris` olmayan numarada `bos_dogrulama` çalıştırır; cevap süresi de üyeliği ele vermez.
- Kilit: aynı işletme + numara için 15 dakikada 5 yanlış parola. "Parolamı unuttum" kilitliyken de çalışır. Portal ayrıca
  cihaz (MAC) başına sayar. Üye olmayan numaranın denemeleri de aynı biçimde sayılır; kilit cevabı üyeliği ele vermez. *Benim kararım.*
- Bugünkü IP başına dakikada 20 istek sınırı yoğun kafede yetmez (bir giriş 3 istek): üye uçları bunun yerine **cihaz
  başına** sınırlanır. Öneri dakikada 60. Aynı girişteki
  `/api/sms` çağrısı bugünkü IP sınırında kalır. *Benim kararım.*

### Silinme
- 730 gün giriş yapmayan üye her gece silinir. *Benim kararım.*
- İşletme aboneliği bitince üyeler durur, abonelik yenilenince kaldığı yerden sürer.

## Cihaz

- **Bekleyen kod** (`Pending`) akışın amacını ve gerekiyorsa parolayı taşır. Parola yalnızca bellekte durur, `Debug`
  çıktısında gizlidir, diske ve denetime yazılmaz, iş bitince ya da kodun süresi dolunca atılır.
- `OTURUM_BASLA` ve `kullanicilar/index.csv` için ad ve soyad **merkezden dönen üyelik kaydından** alınır. Kişi
  anahtarı (telefon) ve 5651 dosya biçimi değişmez.
- Yeni yollar: `/uye-ol`, `/parola-unuttum`, `/yeni-parola`. `/` üye girişidir. `/dogrula` ve `/tekrar-gonder` üç akışta ortaktır.
- Sayfalarda JavaScript yoktur; sekmeler bağlantıdır.
- Denetim olayları: `UYE_KAYIT`, `UYE_GIRIS`, `UYE_PAROLA_HATALI`, `UYE_PAROLA_YENI`, `UYE_SIL`. Parola hiçbirinde yoktur.

### Merkeze ulaşılamazsa
SMS zaten merkezden gittiği için bugün de yeni giriş yapılamaz; davranış kötüleşmez. Açık oturumlar sürer. Kod doğrulandıktan
sonra merkez kesilirse doğrulama 10 dakika saklanır ve sayfa "Yeniden dene" düğmesi gösterir, yeni SMS gerekmez.

## İşletme paneli: Üyeler

- Cihaz panelinde Kayıtlar altında **Üyeler**: ad soyad, maskeli telefon, üyelik tarihi, son giriş, şimdi bağlı mı;
  arama, sayfalama, toplam. Parola ya da parola düğmesi yoktur.
- Kişisel veri sayfasıdır: bugünkü gerekçe ve denetim kuralları aynen uygulanır.
- **Sil** onay ister: önce merkezden siler, sonra o numaranın açık oturumlarını kapatır (`neden=uye_silindi`). Merkez
  silemediyse hiçbir şey değişmez ve hata gösterilir.
- Sayfada not: "Üyelik silinir, yasal internet kayıtları saklama süresi boyunca kalır." 5651 dosyalarına dokunulmaz.
- Silinen kişi yeniden üye olabilir; gelmesi istenmiyorsa engelleme kullanılır.
- **Yönetim'de** (bizim taraf) yalnızca işletme başına **üye sayısı** görünür. *Benim kararım.*

## Geçiş

1. Önce DNS kaydı (kullanıcı) ve merkez kurulur; eski cihazlar yeni uçları çağırmadığı için etkilenmez.
2. Sonra cihaz sürümü çıkar, önce Göztepe (test kanalı). Yeni sürüm sertifikasını alana kadar bugünkü giriş sayfasını
   göstermeyi sürdürür; üyelik ilk geçerli sertifikayla açılır ve bir daha geri dönmez.
3. Güncelleme anında açık oturumlar sürer. Oturumu bitince kişi bir kez üye olur. Numarası aynı olduğu için eski kayıtları
   aynı kişinin altında kalır. Eski kişi listesinden kendiliğinden üyelik **açılmaz** (parolası ve üyelik onayı yok).
4. Merkez eski, cihaz yeniyse üye uçları bulunamaz: sayfa "Üyelik hizmetine ulaşılamıyor" der.

## HTTPS (kullanıcı kararı)

Portal bugün `http://` ile açılır; şifresiz Wi-Fi'da yazılan parola aynı ağdan okunabilir. Bu yüzden bütün üyelik formları
(SMS kodu sayfası dahil) HTTPS'tir.

### Ad ve DNS
- Her cihaza merkez rastgele bir ad verir: `<rastgele>.giris.wificorrect.com`. İşletme adı **kullanılmaz**: sertifika adları
  herkese açık listelerde yayımlanır.
- Genel DNS'e **bir kez** tek kayıt eklenir: `*.giris.wificorrect.com` → sunucunun genel adresi. Kaydı alan adı panelinde
  (guzelhosting) kullanıcı ekler. DNS API anahtarı gerekmez.
- Misafir ağında cihazın dnsmasq'ı **kendi** adını `main.router_ip`ye çözer; trafik cihazda kalır.

### Sertifika
- Cihaz özel anahtarını kendisi üretir (PKCS#8) ve yalnızca imza isteğini (CSR) gönderir. **Özel anahtar cihazdan çıkmaz.**
- Yeni uç `/api/sertifika` (`cihaz_anahtari`, CSR): merkez CSR'deki adın tam olarak o cihazın adı olduğunu denetler, Let's
  Encrypt'ten HTTP-01 ile alır (genel ad sunucuya çözüldüğü için doğrulama sunucuda biter), zinciri döner. Uzun sürerse
  `bekliyor` der, cihaz sonra yine sorar.
- Caddy'ye yalnızca `/.well-known/acme-challenge/` için bir `http://*.giris.wificorrect.com` bloğu eklenir.
- Cihaz her gece bakar, sürenin üçte biri kalınca yeniler ve portalı gece yeniden yükler.

### Portal
- `http://` ilk sayfa kalır (telefonların "ağda oturum açın" bildirimi buna bağlı) ve `https://<ad>/` adresine yönlendirir.
  HTTPS misafir ağında 443'te dinler; güvenlik duvarında yalnızca `br-hotspot`tan cihaza 443 açılır.
- Formlar `http`de hiç gösterilmez ve `http` ile gelen parola işlenmez.
- `/servis` `http`de kalır: internet yokken, sertifikadan bağımsız çalışmalıdır.

### Sertifika yoksa
Üyelik bir kez açıldıktan sonra geçerli sertifika yokken yeni giriş yapılamaz; sayfa "Giriş hizmeti hazırlanıyor" der, açık oturumlar sürer. Buna düşmemek için
kalan gün sağlık raporuna eklenir, yenileme başarısızsa bitişe 20 gün kala Yönetim'de uyarı, 7 gün kala SMS uyarısı çıkar.
*Benim kararım:* şifresiz forma geri dönülmez.

### Sınır
Let's Encrypt bir alan adına haftada sınırlı sayıda (bugün 50) yeni sertifika verir; yenilemeler buna takılmaz. Bugünkü cihaz
sayısı için sorun değildir.

## KVKK

Aydınlatma metni kullanıcı adı, şifre ve abonelik durumunu zaten sayıyor. Üyelik verisinin merkezde tutulduğu, 730 günlük
silme ve üyenin silme talebi metne eklenmeli. Metin avukat onayından geçmeden yayına alınmamalı.

## Sınama

- Merkez: aynı numara iki işletmede ayrı üye; A'nın cihazı B'nin üyesini göremez, silemez, giremez; `zaten` parolayı ve adı
  değiştirmez; kilit; 730 gün; parola hiçbir yanıtta ve `hareket` satırında yok; yetkisiz ve askıdaki cihaz reddi.
- Cihaz: üç akış, iki cihaz tek üye, yanlış parolada SMS gitmez, üye olmayanla aynı cevap, kod sonrası merkez kesintisi,
  silmede oturum kapanır ve 5651 dosyaları bayt bayt aynı kalır, misafir kodu girişi değişmez, TR ve EN.
- HTTPS: başka cihazın adıyla CSR reddi, `http`den gelen parola işlenmez, sertifika yok / süresi dolmuş / yenilenmiş hâller,
  ilk sertifikaya kadar eski sayfa, `/servis` internetsiz açılır.
- Canlı kabul: Göztepe'de iPhone ve Android'in kendiliğinden açılan giriş penceresinde, (gerçek SMS kullanıcının onayıyla).

## Uygulayıcıya kalan

Dosya bölünmesi (`portal.rs` 3310 satır; üyelik ayrı modülde olmalı), tam hata metinleri, yasak parola listesinin içeriği,
gece silme işinin hangi zamanlayıcıya ekleneceği.
