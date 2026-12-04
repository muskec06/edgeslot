# 03 — Uzaktan güncelleme dağıtımı

**Amaç:** Sunucudaki imzalı `.slot` sürümlerinin cihaz gruplarına aşamalı yayılması.

**Oku:** docs/PACKAGE.md (install, rollback, runtime update), 02'nin protokolü.

**Yapılacaklar**
- Hedef durum: cihaz grubu → eklenti/çalışma zamanı sürümü. Cihaz çeker (pull), imzayı kendi güven
  klasörüyle doğrular, mevcut `install` yolunu kullanır; sonuç (`update.json`) rapora girer.
- Aşamalı yayılım: önce küçük yüzde (canary); geri alma oranı eşiği aşarsa yayılım durur.
- Bant genişliği: yalnızca kendi mimarisinin ikilisini indirmek (paket içinden seçim) değerlendirilir.

**Bitti sayılır:** 20 sanal cihazda iyi sürüm hepsine yayılıyor; kötü sürüm canary'de durup geri alınıyor.

**Kapsam dışı:** Panel arayüzü; gerçek sahadaki cihaza yazma (kullanıcının açık onayı gerekir).
