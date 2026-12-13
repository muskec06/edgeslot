# 02 — Aylık saha erişilebilirlik raporu

**Amaç:** Geçmiş yalnız son 24 saati tutuyor (2880 örnek); yönetici ve müşteri "geçen ay izmir sahası yüzde kaç çevrimiçiydi" sorusuna yanıt alamıyor. Saha başına günlük özet ve aylık rapor.

**Oku:** crates/edgeslot-fleet/src/store.rs (`Sample`, `GroupCount`), history.rs (biçim, günlük), sites.rs, report.rs (yazdırılabilir rapor düzeni).

**Yapılacaklar**
- Günlük özet: gün başına ve `--history-by` değeri başına çevrimiçi cihaz-dakika / toplam cihaz-dakika, sorunlu cihaz-dakika; 400 gün tutulur, history.bin içinde (biçim sürümü artar, eski dosya okunur).
- `GET /api/v1/sites/report?month=YYYY-MM` (görüntüleyici+, kapsamlı hesap yalnız kendi sahası): saha başına aylık oran, en kötü gün, kesinti sayısı; `&format=csv`.
- Panel: Sites sayfasında "Monthly report" — ay seçimi, tablo, yazdırılabilir görünüm (rapor sayfası düzeninde).
- Ölçüm: 10 000 cihaz / 64 saha / 400 gün için history.bin büyümesi ve yazma süresi (x86).
- Test: sahte saatle 3 gün, bir sahada 6 saatlik kesinti → oranlar; ay sınırı; kapsam.

**Kapsam dışı:** SLA sözleşme eşikleri ve ceza hesabı, e-posta ile gönderim (dış hizmet).

**Bitti sayılır:** Testler yeşil; demo verisiyle aylık rapor ekranı ve CSV.
