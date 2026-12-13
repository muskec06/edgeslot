# 04 — Toplu değişikliklerde olay özeti

**Amaç:** 1000 cihaza toplu etiket veya kanal değişikliği 1000 olay satırı yazıyor (faz-30/02 açığı); denetim kaydı ve olay listesi bu gürültüyle boğuluyor.

**Oku:** crates/edgeslot-fleet/src/groups.rs (`bulk_labels`), store.rs (`Tx::event`), report.rs, scope.rs (`events_in`: kapsamlı hesabın cihaz olayları).

**Yapılacaklar**
- Toplu değişiklik tek `device.bulk` olayı yazar: kim, ne (set/remove/kanal), kaç cihaz, seçici; cihaz kimlikleri olayın ek alanında (zincir hash'ine dahil, tam liste).
- Cihaz sayfası ve kapsamlı hesap olay görünümü bu olayı cihaz listesinden eşleştirir (kapsamlı hesap yalnız kendi cihaz sayısını görür).
- Eski biçimli kayıtlar okunmaya devam eder; `verify-events` yeni alanla geçer.
- Ölçüm: 1000 cihazlık değişiklikte olay dosyası büyümesi ve istek süresi (önce/sonra, x86).

**Kapsam dışı:** Diğer olay türlerinin sıkıştırılması.

**Bitti sayılır:** Testler yeşil; 1000 cihazda tek olay satırı, cihaz sayfasında görünür.
