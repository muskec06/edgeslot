# 04 — Saha verisi geçmişi

**Amaç:** "Live data" değerlerinin son 24 saati küçük grafikle görünsün (sayaç kWh artışı, sıcaklık).

**Oku:** crates/edgeslot-fleet/src/metrics.rs (halka tampon), devices.rs (clean_preview), web/app.js (live(), seriesChart).

**Yapılacaklar**
- Sunucu belleğinde önizleme anahtarı başına halka (5 dk çözünürlük, 24 saat; yalnız sayılar); `GET /devices/<id>/preview?key=&span=`.
- Panel: değer hücresine tıklayınca grafik; demo geçmişi doldurur.
- Bellek bütçesi ölçülür (10 000 cihaz × 16 değer tahmini ve x86 ölçümü).

**Kapsam dışı:** Kalıcı zaman serisi, dışa veri aktarımı (MQTT köprüsü bu işi yapar), sahaya yazma.

**Bitti sayılır:** Birim testi; görüntü; bellek ölçümü (x86).
