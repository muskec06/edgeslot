# 02 — Aylık saha raporunun kalıcı ve zincirli kaydı

**Amaç:** Aylık saha raporu (faz-32/02) istendiğinde hesaplanıyor; müşteriye verilen SLA rakamının sonradan değişmediği kanıtlanamıyor ve ay başında kimseye gitmiyor.

**Oku:** crates/edgeslot-fleet/src/daily.rs (`sites_report`), alerts.rs (webhook gönderimi), store.rs (`Tx::event_with`), docs/FLEET.md "Monthly site report".

**Yapılacaklar**
- Ay değişince (UTC) sunucu önceki ayın raporunu `data/reports/sites-YYYY-MM.json` ve `.csv` olarak bir kez yazar (atomik); `sites.report` olayı dosyaların SHA-256'sını taşır (denetim zincirinde).
- `GET sites/report?month=` kayıtlı ay için dosyayı döner (`"frozen": true`), içinde bulunulan ay hesaplanır.
- Webhook kuralları `sites.report` olayına abone olabilir (rapor JSON'u gövdede).
- `edgeslot verify-events` + dosya özeti ile raporun değişmediği doğrulanabilir (FLEET.md'de tek komut).
- Panel: dondurulmuş ayda "kayıtlı" işareti ve özet.
- Test: saati ay sonundan ileri al → dosyalar ve olay bir kez; yeniden başlatma ikinci kez yazmaz; dosya değiştirilirse özet tutmaz.

**Kapsam dışı:** E-posta gönderimi (dış hizmet; kullanıcı kararı), PDF.

**Bitti sayılır:** Testler yeşil; demo ile kayıtlı ay uçtan uca (x86).
