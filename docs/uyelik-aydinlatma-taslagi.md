# Aydınlatma metni: üyelik eki (TASLAK, avukat onayı bekliyor)

Üyelik müşteri kanalına çıkmadan önce bu ek avukata onaylatılır ve `src/sablon/aydinlatma.txt` ile panelin İngilizce metnine eklenir.
Onay gelene kadar üründeki metin değişmez. Göztepe'nin test kanalı bu beklemeye dahil değildir.

## Türkçe ek

ÜYELİK KAYDI

* İnternet erişimine üye olarak bağlanmanız halinde adınız, soyadınız, cep telefonu numaranız, parolanızın geri döndürülemez özeti, onay verdiğiniz metnin özeti ile üyelik ve son giriş tarihleriniz kaydedilir. Parolanız düz metin olarak saklanmaz.
* Üyelik yalnızca üye olduğunuz işletmede geçerlidir. Üyelik kaydı, işletme adına hizmet sağlayıcının yurt içindeki sunucusunda tutulur ve başka işletmelerle paylaşılmaz.
* Üyelik kaydınız 730 gün giriş yapmamanız halinde kendiliğinden silinir. Dilediğiniz zaman işletmeye başvurarak silinmesini isteyebilirsiniz.
* Üyeliğin silinmesi, 5651 sayılı Kanun uyarınca tutulması zorunlu internet erişim kayıtlarını etkilemez; bu kayıtlar yasal saklama süresi sonunda silinir.

## English addition

MEMBERSHIP RECORD

* If you connect as a member, we store your first name, last name, mobile number, an irreversible hash of your password, a hash of the text you consented to, and the dates of your registration and last sign-in. Your password is never stored in plain text.
* Your membership is valid only at the venue where you signed up. The record is kept on the service provider's server in Türkiye on behalf of the venue and is not shared with other venues.
* Your membership record is deleted automatically after 730 days without a sign-in. You may ask the venue to delete it at any time.
* Deleting your membership does not affect the internet access records that must be kept under Law No. 5651; those are deleted at the end of the statutory retention period.

## Avukata sorulacaklar

1. Hizmet sağlayıcı ile işletme arasında veri işleyen sözleşmesi üyelik kaydını kapsıyor mu?
2. 730 gün uygun mu?
3. Onay metninin özeti (SHA-256) açık rızanın ispatı için yeterli mi, metnin sürümü ayrıca saklanmalı mı?
