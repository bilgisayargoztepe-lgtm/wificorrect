# Devir notu — kaldığın yerden devam (2026-11-06)

Bu dosya, projeye yeni bir oturumda/hesapta devam eden ajan içindir. Önce bunu, sonra `CLAUDE.md`'deki belgeleri oku.

## Kullanıcıyla çalışma kuralları (zorunlu)
- **Her zaman Türkçe** konuş. Kullanıcı kısa ve doğrudan yanıt ister; "devam edeyim mi" diye sık sorma, uygun varsayılanla ilerle.
- Cihaz komutlarını **sen çalıştırırsın**: `ssh wificorrect` (root, anahtarla; cihaz 192.168.1.110, modem ağı).
  Sunucu: `ssh -i ~/.ssh/gbserver gbserver@192.168.1.109` (sudo parolası **yalnızca kullanıcıda**; sudo gereken işleri
  kullanıcıya terminalde çalıştırtırsın — cmd için: `"C:\Program Files\Git\bin\bash.exe" <betik>`). Claude'un terminal
  panelindeki sudo istemini kullanıcı görmüyor: sudo'lu işi görünür bir PowerShell penceresinde başlat
  (`Start-Process powershell -ArgumentList '-NoExit','-ExecutionPolicy','Bypass','-File','<betik.ps1>'`; betik repoya geçip
  `& "C:\Program Files\Git\bin\bash.exe" scripts/sunucu/merkez-kur.sh` çalıştırır; satır içi `-Command` tırnakları bozuyor).
- İkinci cihaz (Visavis, tünel 10.99.0.10) dükkân ağında değil; merkez üzerinden atlanır:
  `ssh -o HostKeyAlias=192.168.1.115 -o ProxyCommand="ssh -i ~/.ssh/gbserver -W %h:%p gbserver@192.168.1.109" -i ~/.ssh/bocafe root@10.99.0.10`
  (ana makine anahtarı dükkândaki ilk adresiyle kayıtlı).
- Yönetimde "Şimdi güncelle" gibi canlı cihazı etkileyen düğmelere kullanıcı basar (ajanın tıklaması izin denetimine takılıyor).
- **Asla** parola, API anahtarı, belirteç girme/kullanma — kullanıcı sohbete yazsa bile. `openwrt/serverp` dosyasını okuma.
- Gerçek SMS yalnızca kullanıcı açıkça onaylarsa. `/srv/5651` dosyalarını silme. Ağ/güvenlik duvarı değişikliği yalnızca
  ölü adam anahtarıyla (yedek + `systemd-run --on-active=300` geri alma + YENİ bağlantıyla doğrula + iptal).
- Sırlar repoya girmez (repo **herkese açık**: github.com/bilgisayargoztepe-lgtm/wificorrect).
- Cihaz testleri **cihazda** koşar: `bash scripts/test.sh wificorrect [süzgeç]` (~5 dk; aynı anda iki tane çalıştırma).
  Cihaza kurulum: `bash scripts/gelistir.sh` + `ssh wificorrect 'systemctl restart wificorrect-panel wificorrect-portal wificorrect-kaydedici'`.
  Merkez testleri de cihazda: `bash scripts/test-merkez.sh wificorrect [süzgeç]` (`@release`: release derlemesi, uyarıda hata; cihaz testleriyle
  aynı anda çalıştırma). Python testleri (`sh scripts/sunucu/merkez/tests/hepsi.sh python`) Python silinene kadar yalnızca CI'da kalır.
- Merkez kurulumu: `scripts/sunucu/merkez-kur.sh [hedef] [--ikili DOSYA] [--yalniz-denetle] [--kuru]`. Şu anki HEAD'i kurar: ağaç temiz ve itilmiş,
  `test` iş akışı yeşil olmalı; CI yapıtını indirir, sha256 doğrular, sunucuda `kur.sh` çalıştırır (önce tutarlı veritabanı yedeği ve denetim,
  Caddyfile doğrulanmadan kurulmaz; `/giris` 200 vermezse, adım hata verirse ya da kesilirse kendiliğinden önceki kuruluma döner). Kullanıcı çalıştırır
  (sudo). `--yalniz-denetle` canlıya dokunmadan dener, `--kuru` sunucuya hiç bağlanmaz. Elle geri dönüş: `scripts/sunucu/merkez-geri-don.sh [hedef] [ZAMAN]`
  ya da checkout olmadan sunucuda `sudo bash /var/lib/wificorrect/geri-donus/kur.sh --geri-don [ZAMAN]`.

## Yeni bilgisayar kurulumu (2026-10-10'da başka PC'ye geçildi)
- Gerekenler: Git for Windows (Git Bash), Python 3, GitHub CLI (`gh auth login`, hesap bilgisayargoztepe-lgtm), Claude Code.
  Rust gerekmez (derleme ve testler cihazda).
- Repo: `git clone https://github.com/bilgisayargoztepe-lgtm/wificorrect.git` (çalışma dalı `main`).
- SSH: `~/.ssh/config`'e
  ```
  Host wificorrect
      HostName 192.168.1.110
      User root
      IdentityFile ~/.ssh/bocafe
  ```
  Anahtarlar: `~/.ssh/bocafe` (cihaz root) ve `~/.ssh/gbserver` (sunucu). Ya eski PC'den güvenli yolla kopyalanır ya da yeni
  PC'de yeni anahtar üretilip açık anahtar cihazın `/root/.ssh/authorized_keys`'ine ve sunucuda
  `gbserver`'ın `~/.ssh/authorized_keys`'ine eklenir.
- Ağ: cihaz (192.168.1.110) ve sunucu (192.168.1.109) SSH'ı yalnızca dükkânın modem ağından. Dışarıdan çalışılıyorsa
  WireGuard yönetici bağlantısı (`wificorrect-disaridan.conf`) açılır; o zaman cihaz `10.99.0.11`, sunucu `10.99.0.1`.

## Ürün özeti
WifiCorrect: işletmelere yıllık abonelikle satılan 5651 uyumlu, SMS (NetGSM) doğrulamalı misafir internet cihazı.
Cihaz: Debian 13 + Rust ikilisi `wificorrect` (`src/`). Merkez: Rust (`merkez/`, ikili `wificorrect-merkez`; Python hâli `scripts/sunucu/merkez/*.py` silinene kadar duruyor), Caddy 2.6.2 arkasında,
`yonetim.wificorrect.com` (hizmet sağlayıcı), `panel.wificorrect.com` (müşteri), `api.wificorrect.com` (cihazlar),
`cihaz.wificorrect.com` (cihaz paneline geçit), `ap.wificorrect.com` (AP arayüzü). Cihaz ↔ merkez WireGuard (10.99.0.0/24;
merkez .1, Visavis .10, Göztepe .11).
Canlı müşteriler: **Göztepe Bilgisayar = 1537344** (cihaz 192.168.1.110, test kanalı) ve **Visavis** (tünel 10.99.0.10,
kararlı kanal; numarası yönetimde; aşağıda "Visavis").
**Visavis artık yok (kullanıcı 2026-12-19: "visavis yok artık o sadece denemeydi"):** tek canlı cihaz Göztepe. Tünelinin kapalı olması
beklenen durumdur; aşağıdaki Visavis notları yalnızca geçmiş kaydıdır.
**Göztepe merkeze iç adresten gider (2026-12-19):** cihaz merkezle aynı modemin arkasında ve modem cihazdan dış adrese giden isteği içeri
döndürmüyor (tünel ve API zaman aşımına düşüyordu; modemi yeniden başlatmak düzeltmedi). Kullanıcı onayıyla cihazın `/etc/hosts`'una
`192.168.1.109 api.wificorrect.com vpn.wificorrect.com` eklendi (yedek: `/etc/hosts.yedek-20261219-164624`). **Cihaz başka bir yere
taşınırsa bu satır silinmeli**, yoksa orada merkeze ulaşamaz.

## Dallar ve durum (2026-11-06)
**`misafir-uyeligi` (PR #50 birleşti; merkez 2026-12-21 22:14'ten beri canlıda, `*.giris` A kaydı eklendi; cihaz 0.4.31 henüz yayınlanmadı):** misafirler telefon numarası ve parolayla üye olur, ikinci cihazında ad ve soyadını yeniden yazmadan
aynı üyelikle girer (her girişte parola + SMS kodu). Giriş formları `https://<ad>.giris.wificorrect.com`'dadır; ilk geçerli sertifikayla açılır, o güne kadar bugünkü giriş sayfası görünür.
Panelde Kayıtlar → Üyeler. Tasarım `docs/superpowers/specs/2026-12-19-misafir-uyeligi-design.md`. **Yayın sırası:** (1) `*.giris` A kaydı → sunucunun genel adresi (kullanıcı,
guzelhosting); (2) merkez kurulumu (kullanıcı, sudo); (3) test kanalı ve "Şimdi güncelle" (kullanıcı); (4) iPhone ve Android denemesi; (5) aydınlatma eki
(`docs/uyelik-aydinlatma-taslagi.md`) avukatça onaylanmadan müşteri kanalına çıkmaz. Ayrıntı KURULUM_GUNLUGU "Misafir üyeliği".

Repo `bilgisayargoztepe-lgtm/wificorrect` (avsharbeyi'den devredildi). Her şey **`main`**'de (PR #3–#47 birleşti; #2 kapatıldı).
**İki cihaz da 0.4.29** (2026-11-06 bakıldı).
**Merkez Rust'a taşındı (PR #47, dal `merkez-rust`; 2026-11-06 15:09'dan beri canlıda; kullanıcı: "şimdi yap", "1. yoldan birleştir"):** Python merkezinin
tamamı `merkez/` crate'ine (ikili `/usr/local/bin/wificorrect-merkez`) taşındı; birimler aynı ad ve kullanıcılarla Rust alt komutlarını çağırır. Davranış Python'dan
kaydedilen altın kayıtlarla (`merkez/tests/altin/`) sabit; bilinçli farklar `docs/superpowers/specs/2026-11-04-merkez-rust-design.md`'de. Canlıda doğrulandı: ön
denetim TAMAM, geçiş hatasız, 9 dış istek Python'la aynı, iki cihazın raporu (Göztepe 15:10:13, Visavis 15:10:34), ilk sağlık turu (15:14:31), yönetim, cihaz paneli ve AP
(kullanıcı), gerçek doğrulama SMS'i (Göztepe 15:14:42, kullanıcının kendi numarası ve onayıyla). **Python dosyaları sunucuda duruyor, geri dönüş açık:** Python'a dönüş
`--geri-don 20261106-150951` ("(Python)" işaretli dizin; yukarıda "Merkez kurulumu"), veritabanı yedekleri `merkez.db.yedek-20261106-150802` ve `-150951`.
**Kalanlar:** (1) bir hafta izleme, 2026-11-13'e kadar (birimler, sağlık turları, journal'da `HATA`/`panicked`, fail2ban); (2) cihaz temizliği 0.4.30 (plan Task 15, dal `cihaz-temizlik`, KURULUM_GUNLUGU "Cihaz temizliği"; yayın kullanıcı
onayıyla); (3) 2026-11-13'ten sonra kullanıcı onayıyla Python'un
silinmesi ve belgeler (plan Task 16; sunucudaki `/usr/local/lib/wificorrect/*.py`, `logo/` ve `/usr/local/sbin/wc-*` bağları dahil; `kurulum-provasi.sh`'nin Python adımları da kalkar),
kalan sadeleştirme (`final-review.md` "Sadeleştirme adayları": dört atomik yazıcı, iki `chown_grup`, `yonetim.rs` bölme…; kullanıcı "kodları sadeleştir" dedi, bu iş ona sayılır) ve
yönetim SMS sayfasındaki eskimiş "NetGSM bilgileri eski sürümlü cihazlara" metni. Defter ve raporlar: `C:\Users\hp\Desktop\claudecode\wificorrect-merkez\.superpowers\sdd\2026-11-04-merkez-rust\`
(`progress.md`, `final-review.md`; git'e girmez, worktree Task 16'ya kadar silinmez). Ayrıntı KURULUM_GUNLUGU "Merkez Rust'a taşındı".
**İki cihaz da 0.4.28** (uzaktan güncellemeyle; denetim kaydından): Göztepe 2026-10-31 19:13 (19:29 tamam), Visavis 2026-11-01 03:04'te
gece penceresinde (kararlı kanal, 03:15 tamam). Saat doğrulaması iki cihazda tamam: 2026-10-31 `ctl saat` → "doğrulandı (NTP)"; Göztepe
2026-11-02'de elektrik kesintisinden sonraki açılışta "doğrulandı (RTC)".
**Elektrik kesintisi (Göztepe dükkânı, 2026-11-02):** ~09:12'de gitti (cihazın son kaydı 09:11:48, sunucunun 09:10:09; ikisinde de kapanış
kaydı yok). Sunucu 09:37'de açıldı; cihaz BIOS'ta "Restore on AC Power Loss" kapalı olduğu için kendiliğinden açılmadı, 11:59'da açıldı:
misafirler ~2 sa 48 dk internetsiz kaldı.
**v0.4.28** etiketlendi (2026-10-31, PR #45'in birleştirmesi, dal `sade-raporlar`; kullanıcı: "birleştir ve yayınla"; iki cihazda kurulu,
yukarıda): cihaz paneli → Ayarlar → Raporlar
sadeleşti (kullanıcı 2026-10-31: "raporlar kısmı çok karmaşık ve anlaşılmaz … günlük, haftalık, aylık; toplam kullanılan veri, en çok
süre bağlı kalanlar, en çok veri tüketenler olsun; sadeleştir"): Günlük / Haftalık / Aylık sekmeleri, dönem okları, toplam veri ve
kullanıcı sayısı, en çok veri kullananlar ve en uzun bağlı kalanlar (ilk 10, ad + maskeli telefon). Veri cihazın kendi kayıtlarından
(`src/rapor.rs`; merkez raporları değişmedi), bağlı kalma için kaydedici yeni günlük kayıt tutar; her bakış `PANEL_RAPOR`. Aynı sürümde
misafir kodu tür Otel/Pansiyon ya da Yurt'a geçince kendiliğinden açılır. Ayrıntı KURULUM_GUNLUGU "Sade raporlar: günlük, haftalık, aylık".
**`kararli-en-son` (PR #46, merkez + cihaz 0.4.29; birleşti, `v0.4.29` 2026-11-02 20:52'de yayında; kullanıcı: "commit et gönder
birleştir ve yayınla"; merkez 2026-11-02 22:16'da kullanıcı tarafından güncellendi, `wc-surumler.timer` saatte bir çalışıyor;
2026-11-03'te Göztepe 0.4.29, Visavis hâlâ 0.4.28: Kararlı hedefi "en son"a alınmamış olabilir):** (1) Merkez: Sürümler → Kanal hedefleri'nde "Her zaman
en son sürüm" seçeneği (kullanıcı 2026-11-02: "hedef kararlı sürüm her zaman en son sürüm olsun"): kanal GitHub'dan alınmış en yüksek
sürümü hedefler (elle eklenen yerel paketler girmez); merkez GitHub'a saatte bir bakıp yeni sürümü kendisi alır (`wc-surumler.timer` →
`wificorrect-merkez surumler al`). Kurulumdan sonra kullanıcı Sürümler'de Kararlı için (önerilen: Test için de) "Her zaman en son sürüm"ü seçip kaydeder.
Ayrıntı KURULUM_GUNLUGU "Kanal hedefi: her zaman en son sürüm". (2) Cihaz: Bağlı kullanıcılar kartında bugün veri kullanmamış kişide
(ölçüm yok ya da 0 MB) "· Bugün —" yazmaz (kullanıcı 2026-11-02: "bugün mb kullanmamış kullanıcıların yanında bugün ---- yazmasın boş
kalsın"); KURULUM_GUNLUGU "Bağlı kullanıcılar: bugün veri yoksa Bugün yazmaz".
**v0.4.27** etiketlendi (2026-10-30, PR #44'ün birleştirmesi, dal `ozet-mobil-sira`; kullanıcı: "birleştir ve yayınla"): telefonda
Özet'te bağlı kullanıcılar Bugün yeni üyelerin üstünde (kullanıcı 2026-10-30: "mobilde özette bağlı kullanıcılar bugün yeni
kullanıcıların üstünde olsun"; yalnızca CSS + bir sınıf, masaüstü aynı); iki cihazda da kurulu (yukarıda). Ayrıntı KURULUM_GUNLUGU "Özet telefonda: bağlı kullanıcılar yeni üyelerin üstünde".
**v0.4.26** etiketlendi (2026-10-30, PR #43'ün birleştirmesi; kullanıcı: "birleştir ve yayınla"): cihaz paneli WhatsApp Web düzeni,
kırmızı vurgu, bağlı kullanıcılar açılır kartlarda (aşağıda `panel-tasarim`); Göztepe'ye 2026-10-30 22:07'de kuruldu, sonra 0.4.27.
**v0.4.25** etiketlendi (2026-10-29 00:33, `0a76837` = PR #41'in birleştirmesi, #42 içinde; release 00:52'de bitti, 18 dk): Kullanıcılar'da
tablo üstte + saat doğrulanmadan 5651 kaydı yazılmaz (aşağıda); cihazlara 0.4.26/0.4.27 ile geldi.
**v0.4.23** etiketlendi (2026-10-26 18:46, `0944e74` = PR #38'in birleştirmesi; release 19:04'te bitti, 18 dk; tarihler gün.ay.yıl;
ISO + .deb, `release.yml`; `WFC_SSH_PUB` = `~/.ssh/bocafe.pub`): cihaz paneli → Özet → sayılar kutusunda "Bugün kullanılan veri"
(kullanıcı 2026-10-26: "günlük harcanan GB da özette yazsın"; bütün cihazların bugünkü indirme + yükleme toplamı, GB). Ayrıntı
KURULUM_GUNLUGU "Özette bugün kullanılan veri". Öncekiler: v0.4.22 (2026-10-26 10:59, `4951f31`: panel → Portal metinleri işletme
bilgileriyle doldurulmuş görünür, giriş sayfasının alt bilgisinde wificorrect_ logosu), v0.4.21 (2026-10-25 12:10, `8c69bd3`: PPPoE
bağlantı dosyası her pppd başlangıcında ag.toml'dan yenilenir), v0.4.20 (2026-10-24 22:40, `23739c2`: PPPoE düzeltmeleri, cihaz paneli
yönetim gibi, büyük sekme simgesi), v0.4.19 (19:56, `bdc57b4`, logo), v0.4.18 (12:01), v0.4.17 (11:02, PPPoE; hiçbir cihaza
kurulmadı), v0.4.16 (2026-10-18). **İki cihaz da 0.4.23** (2026-10-26, ikisi de "Şimdi güncelle"): Visavis 20:12 (10 dk denetimi
20:28 tamam), Göztepe 20:16 (20:26 tamam). Merkez en son 2026-10-27 00:35'te `main`'den (`2532147`, PR #40)
güncellendi; sunucudaki merkez dosyaları `main` ile aynı (0.4.21–0.4.23 merkezde değişiklik getirmedi).
**Yönetimde müşteri sayfası (yalnızca merkez, PR #39; birleşti, merkezde 2026-10-26 23:50'den beri canlı):** yönetimde müşteri
sayfası sadeleşti (kullanıcı 2026-10-26: "her menüyü açılır pencere şeklinde yap, çok karmaşık olmuş; bazı şeyleri ortak menüde topla;
AP yazısı gibi uzun yazılar tıklayınca açılsın"): üstte hep görünen özet (işletme adı, not, cihaz/lisans/sürüm durumu) ve ortak menü
(Cihaz paneline git, Kayıtlar, Raporlar, Hareketler); altında kapalı gelen açılır bölümler (Parolalar, Lisans ve üyelik, Cihaz, Sağlık,
Güncelleme, Sorun geçmişi; başlığın yanında kısa durum); uzun açıklamalar, geçmiş tabloları ve tehlikeli işlemler bölümün içinde ayrıca
açılır; işlemden dönüşte o bölüm açık gelir. Ayrıntı KURULUM_GUNLUGU "Yönetimde
müşteri sayfası: açılır bölümler".
**Müşteri listesinde üyeliği bitenler gizli (yalnızca merkez, PR #40; birleşti, merkezde 2026-10-27 00:35'ten beri canlı):** yönetimde müşteri
listesi üyeliği biten müşterileri varsayılan göstermez (kullanıcı 2026-10-26: "4511643 müşteriler listesinden kaldır"; Deneme
silinmedi, arşivi ve geçmişi duruyor): "Göster" (`/?bitenler=1`) ile en altta, aramada her zaman çıkar; "Üyeliği bitir" formunda
bunu söyleyen not. Ayrıntı KURULUM_GUNLUGU "Müşteri listesinde üyeliği bitenler gizli".
**`kullanicilar-tablo-ustte` (PR #41, sürüm 0.4.25; birleşti, `v0.4.25` yayında; cihaz güncellemesi kullanıcının kararıyla):**
iki iş tek sürümde (kullanıcı 2026-10-28: saat düzeltmesi "niye ayrı dalda, onu içine sok": `saat-dogrulama` (PR #42) bu dala katıldı;
#41 birleşince #42 de birleşmiş sayılır; 0.4.24 hiç yayınlanmadı). (1) Cihaz paneli → Kullanıcılar → Bağlı kullanıcılar bölümünde tablo
başlığın hemen altında; açıklama, denetim notu ve Sırala / "10 sn'de bir yenile" düğmeleri tablonun altında, bölümün sonunda (kullanıcı
2026-10-27: "bu yazıları sayfanın en altına al"; KURULUM_GUNLUGU "Kullanıcılar: tablo üstte, açıklamalar altta"). (2) Saat doğrulaması: bulgu:
Visavis'te `/srv/5651/gunluk/2026-04-13/` (3 denetim satırı, mühürlü, zincirin ilk satırı, merkezde yedekli; **olduğu gibi kalır**).
Neden: kurucu saati NTP ile düzeltti ama RTC'ye yazamadı (hedefte `hwclock` yok: Debian 13'te `util-linux-extra`); ilk açılışta RTC
2014'teydi, systemd saati kendi paket tarihine (13 Nisan 2026 22:38) aldı, NTP 185 gün ileri atınca gün-kapat o günü mühürledi.
Düzeltme: kurucu RTC'yi yazar ve doğrular (`RTC YAZILDI`) + timesync dosyası + `saat-dogru` işareti; cihazda saat bu açılışta
doğrulanmadan (NTP ya da güvenilir RTC) 5651 satırları `/srv/5651/bekleyen/`de bekler, NTP gelince zamanları düzeltilip doğru güne
yazılır (`ham_zaman=`, SAAT_DOGRULANDI); portal ve Servis beklemez; gün-kapat/temizlik/fabrika saat doğrulanmadan çalışmaz; mühürlü
güne dosya açılmaz; kaydedici aralıkları monoton saatle. `wificorrect ctl saat` durumu gösterir. Ayrıntı ve canlı kabul listesi
KURULUM_GUNLUGU "Saat doğrulanmadan kayıt".
**`panel-tasarim` (PR #43, sürüm 0.4.26; birleşti, `v0.4.26` etiketlendi; cihaz güncellemesi kullanıcının kararıyla):** cihaz paneli
yeni tasarım (kullanıcı 2026-10-29: "cihaz panelini daha teknolojik yap müşteriler için, çok ilkel duruyor; ai slop durmadan profesyonel
bir tasarım diliyle; işlevsellik aynı kalsın", "önce kendi bildiğin gibi yap beğenmezsem söylerim"; ilk deneme grafit çerçeveydi, sonra
"arayüzü whatsapp web gibi yap"): WhatsApp Web düzeni, ad ve logo bizim: solda simgeli dar şerit (W_ işareti, işletmenin baş harfleri,
Çıkış), beyaz liste bölmesi (grup sayfalarında bölümler sohbet satırı gibi, seçilen bölüm sağda CSS `:target` ile; Özet'te bağlı
kullanıcılar), gri başlık çubuklu ve desenli bej zeminli ayrıntı bölmesi; telefonda alt sekme çubuğu ve liste → bölüm (←); işlev aynı.
Vurgu kırmızı (kullanıcı 2026-10-30: "tasarım güzel. yeşil yerine kırmızı ve tonları kullan"; logodaki mercanın koyu tonları), yeşil
yalnızca "bağlı" gibi durum noktalarında. Bağlı kullanıcılar tablo yerine alt alta açılır kartlarda (kullanıcı
2026-10-30: "liste şeklinde olsun yine ama açılır kartlar olsun ok ile"; kapalıyken ad, son görülme, MB, durum; ok ile telefon, MAC, IP,
düğmeler). Logodaki alt çizgi imleç gibi yanıp söner (kullanıcının GIF'lerindeki gibi 0,53 sn; GIF yerine SVG + CSS). Ayrıntı KURULUM_GUNLUGU "Cihaz paneli yeni tasarım: WhatsApp Web düzeni".
**v0.4.18 (PPPoE modemli hatta yeşil durum, PR #28):** PPPoE açık cihaz modemdeyken (PPPoE sunucusu yok, DHCP adresi var) durum kırmızı "PPPoE
sunucusu yanıt vermiyor" yerine yeşil "Modemden bağlı (DHCP); PPPoE ONT'ye takılınca bağlanır" (`pppoe=modemden`, merkez kartında da);
kimlik reddi yine kırmızı. Ayrıntı KURULUM_GUNLUGU "PPPoE: modemli hatta yeşil durum".
**v0.4.17 (PPPoE): `main`'de, yayında, canlı cihazlarda değil** (PR #27, 2026-10-24; CI 7/7 geçti;
spec `docs/superpowers/specs/2026-10-23-pppoe-design.md`, ayrıntı ve canlı kabul listesi KURULUM_GUNLUGU "PPPoE", teknisyen notu
`docs/AP_KURULUM.md` 5. bölüm). İçerik: internet alan portta PPPoE (`ag.toml [pppoe]`, ayrı `wificorrect-pppoe.service` + pppd, VLAN, DHCP hep
açık ve PPPoE metrik 100 ile önde), panel → Ayarlar → Portlar kutusu (3 dk onay akışı), internet yokken giriş sayfasında uyarı + **Servis**
(`10.50.0.1:8080/servis`, parola = AP yönetim parolası, merkezden 5 dk'lık sağlık cevabıyla iner), sağlık raporunda `wan_tur`/`pppoe` +
yönetimde "İnternet" satırı, tünel MTU 1412 (yeniden başlatmadan), yavaşlatma etkin çıkış arayüzünde, MSS düzeltmesi, yönetim `wfcppp`'de
kapalı, dhcpcd çıkış kancası (operatör DNS'i) ve ppp ip-up kancası (yeniden deneme sayacı). Son incelemenin düzeltmelerinden sonra cihaz
testleri 453/453 ve sahte operatörle cihazda (`scripts/pppoe-deneme.sh`, ağ ad alanlarında) 19/19 PASS; merkez testleri 22/22 dosya (merkez son
düzeltmelerde değişmedi); gerçek PPPoE hattında denenmedi. Sırada: Visavis'in 0.4.18'e geçmesi, sonra ilk PPPoE'li müşteride canlı kabul.
Servis parolasının 5 dk'da inmesi için merkez ve cihaz ikisi de ≥ 0.4.17 olmalı (eski merkezde parola günlük eşitlemeyle gelir).
**"Şimdi güncelle" hatası (merkez; PR #49 ile düzeltildi, 2026-12-19 20:22'den beri canlı merkezde, `09be6c2`; geri dönüş `20261219-202224`):** istek, istenen
sürümün değil HERHANGİ bir güncelleme sonucunun zamanıyla tüketiliyordu; önceki kurulumun 10 dk denetimi sürerken basılırsa denetimin sonucu
isteği siliyordu (2026-10-24'te 0.4.15 denetimi 0.4.18 isteğini sildi). Artık yalnızca istenen sürümün sonucu tüketir (`merkez/src/api.rs` `saglik`;
test `hemen_bayragi_baska_surumun_sonucuyla_tukenmez`). Sürümler'deki hedef
listesinde en yeni sürüm en üstte.
**Yönetim sol menü (2026-10-24, kullanıcı kararı; yalnızca merkez):** menü solda ve gruplu: Müşteriler (Müşteri listesi, Yeni
müşteri, Bekleyen cihazlar) · Kayıtlar (Hareketler, Eski arşivler) · Ayarlar (Engel listeleri, SMS ayarları, Uyarı ayarları,
Sürümler, Hesabım) · Çıkış; gruplar ok işaretiyle aşağı açılır (açık sayfanın grubu açık), telefonda menü gizli, üst şeritteki ☰ düğmesi açar (cihaz paneli gibi). Bütün cihazların admin parolası Hesabım'da
(`/admin-parolasi` yalnızca kaydeder; açılınca Hesabım'a yönlenir). Müşteri paneli (panel.wificorrect.com) üst şeritte kaldı.
**Logo (2026-10-24, dal `logo`):** yeni wificorrect_ logosu (kullanıcının kiti `Desktop/logo`) yönetimde sol menünün başında, müşteri panelinde ve giriş sayfalarında; sekme simgesi W_ ikonu (sonra büyütüldü, PR #33). Cihaz panelinde 0.4.19'da üst şeridin ortasındaydı (müşteri numarası yok); 0.4.20'de (PR #34, kullanıcı isteği) cihaz paneli yönetim gibi: üst şerit yok, lacivert sol menü (üstte logo, en altta işletme adı + Çıkış), mavi vurgu, menüde simge yok. Sayfaya gömülü (CSP/Caddy değişmedi). Ayrıntı KURULUM_GUNLUGU "Logo ve sekme simgesi".
**DNS (2026-10-24):** `*.ap.wificorrect.com` joker A kaydı eklendi (Güzel Hosting, merkezin dış IP'si; `ap` ile aynı). Müşteri başına
AP adresi (ör. `k7f3q9.ap.wificorrect.com`) işi için; kullanıcı kararı: `wificorrect.com` altında kalınacak, ayrı alan adı yok. Kod
henüz yok (tasarım bekliyor; KURULUM_GUNLUGU "AP arayüzü — merkez" → "Bilinen risk").
**Cihaza kurulum `gelistir.sh` ile değil**: yeni sürüm → `v*` etiketi (release ~20–25 dk) → Yönetim → Sürümler → "GitHub'dan
yeni sürümleri al" → kanal hedefi (Göztepe **test**, Visavis **kararlı**: ikisinin de hedefini seç) → müşteri sayfasında
"Şimdi güncelle" (kullanıcı basar) ya da 03:00–06:00 penceresi (`kararli-en-son` merkeze kurulunca: merkez GitHub'a saatte bir bakar,
"Her zaman en son sürüm" seçili kanal yeni sürüme kendiliğinden geçer; elle alma ve hedef seçimi gerekmez). Acil yerel deneme: cihazda `scripts/paket.sh` ile .deb, sunucuda
`sudo -u wcpanel /usr/local/bin/wificorrect-merkez surumler ekle DOSYA SURUM` (gelistir.sh paketli cihazı paketten saptırır).
Merkez her güncellemede yeniden başlar ve bellekteki oturumlar düşer (yönetime yeniden giriş gerekir).
**PPPoE açık bir cihaza (sağlık kartında "İnternet: PPPoE …") 0.4.17'den eski bir sürüm asla hedeflenmez** (kanal hedefi ya da "Şimdi
güncelle"): eski paket `wificorrect-pppoe.service`'i kaldırır, pppd bir sonraki açılışa kadar çalışır, sonra PPPoE de Servis de yoktur;
yalnızca PPPoE'li hatta cihaz internetsiz kalır ve yerinde düzeltilemez. Merkez engellemez (yalnızca bu uyarı).

Bitenler (canlıda):
- ISO (Debian netinst + preseed + .deb), GitHub'da QEMU duman testi (`iso.yml`), `release.yml` yalnızca `v*` etiketinde.
- Parolalar: müşteri parolasını yönetici yazar; tek admin parolası (merkezden bütün cihazlara).
- Uzak panel (spec 2026-10-08): giriş yalnızca panel.wificorrect.com'dan → `cihaz.wificorrect.com`; telefondan denendi, çalışıyor.
- **Panel görünümü** (2026-10-24'ten yönetim gibi: üst şerit yok, lacivert sol menü, mavi vurgu; önce örnek görseldeki koyu üst
  şerit + kırmızı vurgu): menü Özet, Kullanıcılar, (Misafir kodları), Kayıtlar, Ayarlar (Admin Ayarlar'ın içinde); grup
  sayfalarında simgeli kutucuklar + başlıklı bölüm kutuları. **Özet**: kısayollar (Bağlı
  kullanıcılar, Site/IP ara, Yasaklı siteler), Bağlı Kullanıcılar, sayılar, Bugün Yeni Üyeler, SMS ve Disk halkaları
  (telefon/MAC yok; her bakış `PANEL_OZET` denetimi).
- **Hız ve yavaşlatma** (spec `docs/superpowers/specs/2026-10-10-hiz-ve-kullanim-design.md`): nft `inet wfc_hiz` IP başına
  sayaç (`/etc/wificorrect/hiz.nft`), kaydedici 5 sn'de `/run/wificorrect/trafik.json`; Bağlı kullanıcılar tablosunda
  ↓/↑ Mb/sn, Bugün MB, sıralama, 10 sn yenileme; Yavaşlat 1/2/5/10/20 Mb/sn (HTB + meta priority, MAC'e bağlı, kaldırılana
  kadar), Yavaşlatılmış cihazlar bölümü; izinli cihazlar da görünür. Kabul: `scripts/hiz-deneme.sh` (sahte istemci; WAN'ı
  ~100 sn doldurur, sakin saatte) 2026-10-10'da 5/5 PASS. Canlıya kurulum ölü adam anahtarıyla yapıldı.

- **Merkezde sağlık izleme + SMS uyarısı** (spec `docs/superpowers/specs/2026-10-11-saglik-izleme-design.md`): cihaz 5 dk'da
  bir `/api/saglik`; merkezde `wc-saglik.timer` kurallar + NetGSM genel SMS (`netgsm.py`); Yönetim'de "Sağlık izleme: son tur",
  Açık sorunlar, müşteri sağlık kartı, sorun geçmişi, **Uyarı ayarları** (telefon + deneme SMS'i; 2026-10-20'de kullanıcının
  numarası girildi, uyarılar açık, günlük sınır 20, deneme SMS'i ulaştı).
  Merkez testleri `WC_TEST` ile gerçek SMS'i reddeder.
- Yönetim → müşteri sayfası **"Cihaz paneline git"** (yönetici geçiş belirteci; çıkış yönetime döner, müşteri oturumu düşmez).
- Caddy düzeltmeleri (PR #8): `header_up Cookie "…" ""` Caddy 2.6.2'de Cookie'yi EZİYORDU (cihaz oturumu her istekte
  yenileniyor, formlar CSRF'ye takılıyordu) → `"wcc=[^;]*" "_"`; CSP `form-action`'a panel ve yönetim eklendi (çıkış).
  Caddyfile değişikliğini kurmadan önce sunucuda `caddy adapt --config … --adapter caddyfile` ile denetle.
- **İşletme türü + misafir kodu** (PR #9, spec `docs/superpowers/specs/2026-10-11-isletme-turu-misafir-kodu-design.md`):
  Ayarlar'da tür (kafe/otel/yurt/diğer; seçilmemişse Özet uyarısı, merkeze eşitlenir); otel/yurtta **Misafir kodları**
  (ad, soyad, TC ya da pasaport+uyruk, oda, 24 sa–1 ay; 6 haneli kod, TR+EN fiş, iptal/uzat). Portal TR/EN, "Otel misafiriyim".
  5651'de kimlik `telefon` sütununda (`TC:…`, `PASAPORT:UY:NO`), ekranlarda maskeli, URL'de opak kimlik. Cihazda sahte
  istemciyle uçtan uca geçti (2026-10-12). Canlı cihazda tür **seçilmemiş**, misafir kodu kapalı. Aydınlatma metni cümlesi
  hukukçu onayı bekliyor. Bilinen: seçilen tür panelden "seçilmemiş"e geri alınamaz.
- **Uzaktan güncelleme** (PR #12, spec `docs/superpowers/specs/2026-10-12-uzaktan-guncelleme-design.md`; ayrıntı
  KURULUM_GUNLUGU "Uzaktan güncelleme"): kanallar test/kararlı, müşteri başına kanal (Göztepe = test), 03:00–06:00 penceresi,
  sha doğrulama, eski paket saklanır, eski ikilinin yazdığı `denetle.sh` + 5 dk zamanlayıcı 10 dk sonra sağlıksızsa geri döner,
  başarısız sürüm tekrar kurulmaz. Canlıda uçtan uca geçti (0.4.0→0.4.1 tamam, bozuk 0.4.2 geri alındı, 0.4.1→0.4.0 tamam).
  Kanal hedefleri şu an boş. Bilinen küçükler: hedef kaydında mesaj yok; müşteri sayfası "Cihaz → Sürüm" günlük eşitlemeye
  kadar eski; ilk güncellemede eski sürümün paketi merkezde yoksa `onceki_paket_yok` (0.4.3 GitHub'dan alınmalı).
- **Sade özet + bağlı kullanıcılar** (PR #10, #11): özet kısayolsuz, SMS/Disk yok; bağlı kullanıcıda yeşil nokta + bağlı dakika
  (15 dk'dan kısa kopmada sürer). Kullanıcılar tablosu: Durum · Telefon · Ad · Bugün MB · Son görülme · ↓ · ↑ · Yavaşlat · Kes ·
  MAC · IP. Kaynak: kaydedici 30 sn'de `state/varlik.json` (45 gün).
- Küçük işler (PR #6): bozuk `hiz_sinir.json`'un üzerine yazılmaz; 10 sn yenileme yalnızca `/oturumlar`; panel tam genişlik.
- **AP kurulumu → AP arayüzü** (PR #21–#26, 0.4.11–0.4.16; ayrıntı KURULUM_GUNLUGU "AP kurulumu", "AP yan odası",
  "AP arayüzü — merkez/cihaz"; teknisyen rehberi `docs/AP_KURULUM.md`): panel → Ayarlar → AP kurulumu: etiketteki adres →
  "Bağlan" (ARP yoklaması, yan oda = macvlan + ayrı ağ ad alanı + SOCKS aracı) ya da "Otomatik bul", yabancı DHCP denetimi,
  AP adresleri (kaydederken MAC sabitlenir), "AP arayüzüne git" → ap.wificorrect.com (merkez belirteci + `wca` çerezi + cihazda
  aktarım). 0.4.16: AP'nin HTTPS'i tercih edilir (modern ZyXEL girişi HTTP'den aktarılınca `/login`'e dönüyordu), "HTTP ile aç".
  Müşteriye özel **AP yönetim parolası** merkezde üretilir (yönetimde ve cihaz panelinde görünür); AP'ye panel parolası yazılmaz.
- **KVKK veri sorumlusu bilgileri** (0.4.12): Ayarlar → İşletme'de adres, telefon, e-posta, KEP; aydınlatma metni işletmeden bağımsız.
  Mobilde kullanıcılar tablosu sığar (Son görülme önde, Bugün MB sonra).
- **Kolay bağlama** (PR #23, 0.4.13): bağlanmamış cihaz merkeze 2 dk'da bir bildirir; müşteri aynı internet adresinden
  panel.wificorrect.com'a girince cihaz kendiliğinden bağlanır. Visavis böyle bağlandı.
- **ISO gerçek donanımda** (PR #24, 0.4.14): preseed initrd'de, kurulum belleği kimlikle seçilir (takılı başka kurulum diski
  karışmaz), `firmware-realtek`, iç disk yoksa boş USB belleğe kurulum. 0.4.15: boş/bozuk panel sertifikası yeniden üretilir
  (Visavis'te 0 baytlık `panel.crt/key` görüldü), monitörsüz açılış için EFI `startup.nsh`.

## Visavis (denemeydi, 2026-12-19 itibarıyla yok; geçmiş kaydı)
- J1900; ISO 0.4.13 ile 7,5 GB USB belleğe kuruldu, kolay bağlamayla bağlandı; tünel 10.99.0.10, **kararlı** kanal, 0.4.16.
- Portlar bu kutuda Göztepe'ninkinden farklı: internet **sol** port (`enp1s0`), misafir **sağ** port (`enp3s0`). Kurulumda
  internete çıkan port internet portu olur (`ag-ilk`); taşırken kablolar aynı porta takılmalı.
- Şu an geçici olarak dükkân dışında, ev fiber hattında (modem arkasında DHCP). Tünel bu dış sabit hatta günlerce sorunsuz
  (8–9 ms): 2026-10-13'te planlanan "dış sabit hatta tünel denemesi" tamam. Dükkândayken (merkezle aynı modem) dış adresten
  tünel kurulmamıştı (hairpin NAT); o zaman elle `wg set wfc peer … endpoint 192.168.1.109:51820` yapıldı.
- Misafir tarafında AP: **ZyXEL VMG1312-B10D** (fabrika adresi 192.168.1.1; yan odayla bulundu, HTTPS'ten yönetildi). Ayarlar
  (2026-10-19): LAN 10.50.0.2/24, DHCP kapalı, IPv6 kapalı (RA/DHCPv6 misafirlere gitmesin), Wi-Fi "VISAVIS" şifresiz, yönetim
  parolası = AP yönetim parolası (kullanıcı girdi); panelde AP adresi 10.50.0.2 kayıtlı, MAC 8c:59:73:a4:14:14 sabit; yan oda
  kapatıldı; yabancı DHCP denetimi temiz. Bu modelde ana ağ için **istemci yalıtımı yok** (yalnızca "Guest WLAN" kipinde var,
  o kip ZyXEL'in kendi adres dağıtımına geçtiği için kullanılamaz): misafirler birbirini görebilir; kalıcı çözüm yalıtımlı AP.
- İlk gerçek misafir SMS girişi 2026-10-19 00:44; 24 saatlik rapor temiz (servisler, hata, yedek, bütünlük).
- **Monitörsüz açılış (2026-10-19, Göztepe'de denendi):** bu BIOS (AMI Aptio CRB, CLBTM210 06/01/2015; iki kutuda aynı) UEFI
  açılış kayıtlarını saklamıyor: kurulumda yazılan `Boot0000 debian` sonra yok, çalışırken BootOrder/ConOut gibi hiçbir genel
  değişken görünmüyor; cihaz her açılışta `\EFI\BOOT\BOOTX64.EFI` yedek yolundan açılıyor. **Düzgün kapanıştan sonra ekransız
  açılış çalışıyor** (36 sn). **Elektrik kesintisinden (fiş çekme) ya da düğmeye basılı tutup kapatmadan sonra ekransız açılış
  çalışmıyor:** UEFI kabuğunda kalıyor ve `startup.nsh` hiç çalışmıyor (betiğin diske yazdığı iz oluşmadı; büyük ihtimalle kabuk
  diski görmüyor) → yazılım güncellemesiyle çözülmez. Sahte ekran (çevirici; Linux'ta `HDMI-A-1 connected`) takılıyken her
  durumda açılıyor. Çözüm: her kutuya sahte ekran fişi/çevirici + BIOS'ta "Restore on AC Power Loss = Power On" (şu an kapalı:
  elektrik gelince kendiliğinden açılmıyor; bu BIOS ayarları saklıyor mu, ayar sonrası fiş çekerek denenmeli). Tanı betiği
  (ekrana ve `\EFI\wificorrect\kabuk.txt`'ye iz yazar, GRUB'u doğrudan başlatır): Göztepe'de `/root/wfc-startup-tani.nsh`;
  ESP'de şu an paketteki `startup.nsh` var.
- Kurulum sırasında bulunan: kötü kablo sağ portu 100 Mb/yarım çift yönlü ve rx=0 gösterdi; kablo değişince düzeldi.

## Sıradaki işler
**PPPoE düzeltmeleri — YAPILDI (2026-10-24, dal `pppoe-duzeltmeler`, sürüm 0.4.20; ayrıntı KURULUM_GUNLUGU "PPPoE düzeltmeleri"):**
ilk gerçek PPPoE denemesinin (2026-10-24, Göztepe, Türk.net, VLAN 35, PAP; bağlandı: 18:56:49) üç bulgusu. İlk denemeler (18:39–18:40)
"Authentication failed" aldı çünkü Türk.net aynı hesapla tek oturuma izin veriyor ve modemin kopan oturumu birkaç dakika açık kalıyor
(~4 dk beklenince bağlandı; bilgiler doğruydu) — ONT denemesinde modemin kablosu çıkarılıp ~4 dk beklenmeli (merkez o sırada
internetsiz: Visavis'te yeni misafir SMS alamaz). Düzeltilenler: (1) PPPoE kopunca bayat DNS (0000usepeerdns'in yedeği) geri gelmez,
DNS internet portunun DHCP'sinden yeniden kurulur (`ip-up.d` yedeği siler, yeni `ip-down.d/wificorrect` → `dhcpcd -n <port>`, yalnızca o
portun dhcpcd'si çalışıyorsa); (2) `maxfail 1` (her başarısız denemede pppd çıkar, birim 10 sn → 5 dk bekletir; gerçek BRAS reddi PADT ile
kapatınca pppd'nin holdoff'u işlemiyordu: dakikada 9 deneme) + kablo internet portuna takılınca (`dhcpcd.exit-hook`, CARRIER) PPPoE hemen
yeniden dener; (3) internet koşulu = rota + etkin yoklama (1.1.1.1 / 8.8.8.8 / 9.9.9.9 :443, en çok 1,5 sn): ONT'nin VLAN'sız ağı ya da
interneti kesik modem artık giriş sayfasında uyarı + Servis gösterir, panelde yeşil "Modemden" yerine PPPoE'nin kendi durumu; PPPoE
kapalıyken yeni durum `internet_yok` "Adres alındı ama internete çıkılamıyor…" (merkez kartında "adres var ama internet yok", kırmızı).
Göztepe'de PPPoE **açık** (Türk.net bilgileri + VLAN 35 kayıtlı; modemdeyken zararsız, durum yeşil "Modemden") ve 0.4.23 kurulu
(2026-10-26 20:16): ONT denemesinde kablo modeme dönünce DNS kendiliğinden düzelmeli (olmazsa `ssh wificorrect 'dhcpcd -n enp3s0'`).
ONT canlı kabulü henüz yapılmadı; liste KURULUM_GUNLUGU "PPPoE düzeltmeleri" sonunda.
**SMS merkezden — BİTTİ (2026-10-14, PR #17, v0.4.8):** misafir doğrulama SMS'i (NetGSM OTP + Twilio Verify) merkezden
(`/api/sms`, `/api/sms-dogrula`; sabit şablon, 6 hane, cihaz başına 300/gün, yabancı 20/gün; merkeze ulaşılamazsa "Şu an kod
gönderilemiyor…"). Cihazda NetGSM/Twilio sırrı yok (eski dosyadan temizlendi). Merkez SMS ayarları Yönetim → SMS ayarları'nda
(NetGSM girildi, deneme modu kapalı, Twilio kapalı). Canlı: merkezden gerçek OTP (kullanıcı onayı, kendi numarası) ulaştı;
cihaz 0.4.8'e uzaktan güncellendi; deneme modunda sahte misafir uçtan uca giriş yaptı, deneme modu geri kapatıldı.
Ertelenmiş küçükler: SMS ayarlarında Twilio sırrı silinemiyor; `ctl saglik` ile panel aynı anda kaydederse küçük yarış;
5 sn/işlem zaman aşımı DNS'i kapsamaz.
**Hazır engel listeleri — BİTTİ (2026-10-14, PR #18, v0.4.9):** kumar (HaGeZi gambling), yetişkin (HaGeZi nsfw + StevenBlack),
zararlı (HaGeZi tif.mini + USOM; USOM şu an HTML döndürüyor, kaynak hatalı sayılıyor, diğeri yetiyor). VPN/proxy kategorisi yok
(kullanıcı kararı). Merkez `wc-listeler.timer` 04:30, Yönetim → Engel listeleri; kategori hiç güncellenemez ya da 48 sa eskirse
"Merkez" satırıyla sağlık uyarısı. Cihaz dnsmasq `servers-file` + SIGHUP; panel Yasaklı siteler → Hazır listeler (varsayılan açık).
Canlı ölçüm (561.821 alan): dnsmasq RSS ~3 MB → ~47 MB; SIGHUP'ta DNS ~4 sn duruyor (yalnızca liste değişince, günde ~1);
bet365/pornhub NXDOMAIN, google/netgsm/banka/e-Devlet/bağlantı denetimi açık. `wc-listeler.service` USOM hatası yüzünden
çıkış 1 veriyor (zararsız). Ertelenmiş küçükler: `.superpowers/sdd/2026-10-14-hazir-engel-listeleri/progress.md`.
**Haftalık ve aylık raporlar — BİTTİ (2026-10-14/15, PR #19 + #20; alan adı listesi kaldırıldı, cihaz panelinde Ayarlar → Raporlar, v0.4.10; canlıda):**
spec `docs/superpowers/specs/2026-10-14-aylik-rapor-design.md`, plan `docs/superpowers/plans/2026-10-14-raporlar.md`.
Müşteri paneli menüsünde "Raporlar" (önce haftalar, sonra aylar), yönetimde müşteri sayfasında bağlantı; gerekçe/hareket yok
(kişisel veri yok). Engellenenler bölümü yok (kayıtta engel işareti yok), yazdır düğmesi yok (JS yok; Ctrl+P notu + print CSS).
Kurulum: `merkez-kur.sh` (kullanıcı, sudo), sonra hemen görmek için `sudo systemctl start wc-istatistik` (ilk çalıştırma
bütün arşiv günlerini bir kez hash'ler).
**Merkez yedeği YOK (2026-10-15 tespiti):** merkez.db, WireGuard sunucu anahtarı/kayıt listesi ve arşivler yalnızca
gbservers diskinde; `tasi-paketle` yalnızca sunucu çalışırken işe yarar. **Kullanıcı kararı (2026-10-19): "yedekler önemli
değil"** — gece yedeği yapılmayacak. Bilinen sonucu: merkez.db ve WireGuard sunucu anahtarı kaybolursa yeni merkez cihazları
tanımaz, tüneller kurulamaz, her cihaz yeniden bağlanmalı (tünel olmadığı için büyük ihtimalle yerinde). Cihazlar kendini
silmez (`MERKEZ_TANINMADI`, `src/ctl.rs`), lisans tarihi dolana kadar bağlı misafirlere hizmet verir ve 5651 kayıtlarını tutar;
ama SMS merkezden gittiği için yeni misafir giriş yapamaz. Sunucuda ayrıca Emek ERP, Kurye API, OSRM/Nominatim, PostgreSQL, Samba, xrdp ve başka işletmelerin web
siteleri çalışıyor — müşteri artınca merkezi ayrı sunucuya al.
**Ertelenenler (2026-10-19, kullanıcı: "sonra yapacağız"):**
- **Sunucu tek komutla kurulum:** `wificorrect-sunucu` .deb + `sunucu-kur.sh` (boş Ubuntu/Debian'da tek komut; Caddy, fail2ban,
  WireGuard, merkez, servisler; yalnızca yönetici kullanıcı adı/parolasını sorar; sonunda DNS, port, sertifika ve NetGSM IP'si
  kontrol listesi) + eski sunucudan "taşı" (müşteriler + tünel anahtarı; yoksa bütün cihazlar yeniden bağlanır). Alan adları
  sabit (cihaz programında 100'den fazla yerde `wificorrect.com`). Dikkat: gbservers'ta Caddy ortak — `caddy.service`
  `Caddyfile.main`'i çalıştırır, o da `/etc/caddy/Caddyfile`'ı (bizim; `kur.sh` bütünüyle yazar) ve `siteler*.caddy`'yi
  (Emek Koltuk, paketatmaca, 128bitbilgisayar … 10'dan fazla site) içe alır; paket yalnızca kendi dosyasını eklemeli.
  Windows sunucu: doğrudan değil (systemd, WireGuard + nftables, rrsync yedek hesapları, fail2ban Linux'a özgü); gerekirse
  Hyper-V'de Ubuntu sanal makine.
- **Router kipinin geri kalanı** (PPPoE 0.4.17'de yapıldı, canlı cihazlara henüz kurulmadı: yukarıda "Dallar ve durum"): işletme ağı (3. port) ve personel Wi-Fi'ı şimdi
  gerek yok (kullanıcı: işletmenin kendi cihazı olmayacak); ONT'nin yerine geçmek yok (SFP yuvası yok, operatör ONT'yi seri
  numarasıyla yetkilendiriyor). PPPoE'de 1492'den büyük MRU (RFC 4638) gerekirse ileride eklenir.
**Bulgular 2026-10-13:** cihaz telefon (mobil) hattına alınınca HTTPS/sağlık raporu çalışıyor ama WireGuard 1–2 dk sonra kesiliyor
(büyük olasılıkla mobil operatör engeli). Dış sabit hatta tünel denemesi yapıldı (Visavis, ev fiber hattı, günlerce sorunsuz);
mobil hat gerekirse tüneli HTTPS/443 kılıfına almak. NetGSM izinsiz-IP reddi (dinamik IP) SMS'i merkeze taşıma sebebi.
Monitörsüz açılış: yukarıda "Visavis". Uzaktan AP yönetimi yapıldı (0.4.11–0.4.16, "Bitenler"); yedek yol `scripts/ap-ac.ps1`
(SOCKS üzerinden ayrı Chrome).
**Güvenlik notları (2026-10-19 bakıldı):** misafir tarafında cihaza yalnızca DNS 53, DHCP 67 ve giriş sayfası 8080 açık; özel
ağlara (modem ağı, tünel) iletim kapalı. Giriş sayfası HTTP: açık Wi-Fi'de ad, telefon ve kod havada açık gider (kod isteyen
cihazın MAC'ine bağlı, başka cihazda işe yaramaz); MAC kopyalayan biri giriş yapmış misafirin adına çıkabilir (MAC tabanlı
bütün sistemlerde var). Misafirler AP'nin kendi yönetim sayfasına ulaşabilir (trafik cihazdan geçmez) → AP parolası şart.
gbservers: sshd parolayı yalnızca 192.168.1.0/24 (modem .1 hariç), Tailscale 100.64/10 ve localhost'tan kabul ediyor, dışarıdan
yalnızca anahtar; Samba (139/445), xrdp (3389) ve 9090 bütün arayüzlerde dinliyor → dükkân modeminin Wi-Fi şifresi
müşterilere verilmemeli.
Kullanıcının onayladığı sıra (2026-10-11; donanım bekçisi hariç): ~~1 küçük işler~~ · ~~2 sağlık izleme~~ ·
~~3 merkezden uzaktan güncelleme~~ · ~~4 hazır engel listeleri~~ · ~~5 aylık rapor~~ · **6 personel kodu ile giriş** ·
7 imzalı resmi talep raporu · 8 online ödeme (`veri.lisans_uzat`; 2026-10-26 konuşuldu: ödeme kuruluşuna başvuru — iyzico,
PayTR ya da banka sanal POS'u; müşteri kuruluşun kendi ödeme sayfasına yönlenir, kart bilgisi merkeze gelmez —, wificorrect.com'da
sözleşme/iade/KVKK sayfaları, her ödemeye e-Arşiv/e-Fatura; kullanıcının kararı bekleniyor: hesap var mı, yıllık ücret ve KDV,
taksit, otomatik yenileme) · ~~9 merkezi Rust'a taşıma~~ (2026-11-06 canlıda; Python'un silinmesi yukarıda "Dallar ve durum"). Zaman damgası: kontör alınınca. İki aşamalı giriş istenmedi.
Ertelenmiş küçük bulgular: `.superpowers/sdd/*/progress.md` (yalnızca bu makinede).
Bekleyen kullanıcı işleri: Göztepe'de PPPoE düzeltmelerinin (0.4.20/0.4.21) ONT canlı kabulü (KURULUM_GUNLUGU "PPPoE düzeltmeleri"), Göztepe'de Ayarlar → Giriş yöntemleri'nde misafir kodu kutusunun işaretlenmesi (tür otel ama `giris.misafir_kodu = false`; 0.4.28 kutuyu yalnızca tür değişirken açar), ilk PPPoE'li müşteride canlı kabul (yanında yedek modemle; liste KURULUM_GUNLUGU
"PPPoE" sonunda; gerçek SMS yalnızca açık onayla); iki J1900'de BIOS → "Restore on AC Power Loss = Power On" (monitör + klavyeyle; sonra fiş çekip
kendiliğinden açıldığını dene) ve yeni kutulara sahte ekran fişi; Göztepe'nin TP-Link'inin yönetim
parolasını AP yönetim parolasına çevirmek (2026-10-16'ya kadarki kural panel parolasıydı); aydınlatma metni (misafir kodu
cümlesi ve yeni veri sorumlusu kalıbı) için hukukçu onayı; AP canlı kabul listesinin kalanı (KURULUM_GUNLUGU "AP arayüzü —
cihaz": Göztepe TP-Link'in yeni yoldan açılması, iPhone/Özel Geçiş, süre dolumu sayfası, `ap-ac.ps1 -Tunel`).

## Açık küçük notlar
- `tiny_http` 0.12 TaskPool yarışı (2026-12-21; http ve https portalda, üyelikten önce de vardı): onlarca bağlantı aynı anda gelirse bir istek, sessiz
  bir bağlantının arkasında kalabiliyor (yük altında 292 koşuda 4); sayfa yenilenince geçer. Kalıcı çözüm kütüphaneyi yamalamak: `spawn`'da
  `waiting_tasks == 0` yerine `waiting_tasks <= queue.len()`. Dükkânda takılma görülürse yapılır.
- PPPoE geliştirmesinden Göztepe'de kalanlar (2026-10-23/24; zararsız, gerekirse silinir): Debian paketleri `ppp` (2.5.2; 0.4.17'den beri
  paketin Depends'inde), `pppoe` (yalnızca `scripts/pppoe-deneme.sh` için, Depends'e girmez) ve `libpcap0.8t64`; çekirdek modülleri
  `ppp_generic`/`pppox`/`pppoe`/`slhc`; `/root/pppoe-deneme.sh` ve `/root/pppoe-deneme/` (deneme günlükleri). `wificorrect-pppoe.service`
  iki cihazda da kurulu; Göztepe'de etkin (PPPoE açık; modem ağında sunucu olmadığı için döngüde: "activating", zararsız), Visavis'te
  devre dışı (PPPoE kapalı).
- AP (TP-Link TL-WA901ND, 10.50.0.2) menzili zayıf; kullanıcı sonra ilgilenecek (iletim gücü High, kanal 1/6/11, 20 MHz).
- Monitörsüz açılış ve J1900 donması için GRUB ayarı `deploy/debian/etc/default/grub.d/wificorrect.cfg` (cihazda uygulandı);
  ekransız açılmayan J1900'lerde sahte ekran (çevirici) işe yarıyor; ayrıntı yukarıda "Visavis → Monitörsüz açılış".
- Ertelenmiş küçük bulgular ve verilen bütün kararlar: `.superpowers/sdd/*/progress.md` (git'e girmez, yalnızca bu makinede).
