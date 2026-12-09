# 01 — Cihaz metrikleri

**Amaç:** Cihaz sayfasında son 24 saatin bellek, eklenti yeniden başlatma ve nabız gecikmesi grafiği; filo listesinde küçük eğilim çizgisi.

**Oku:** crates/edgeslot-fleet/src/devices.rs (heartbeat, Live, history), web/app.js (deviceView, lineChart).

**Yapılacaklar**
- Sunucu: cihaz başına halka tampon (1 dk çözünürlük, 24 saat = 1440 nokta; bellek, toplam yeniden başlatma, çalışan/sorunlu eklenti sayısı). Yalnız bellekte; sunucu yeniden başlarsa boş başlar (karar DECISIONS'a).
- `GET /api/v1/devices/<id>/metrics?span=1h|6h|24h`.
- Panel: cihaz sayfasında "Metrics" kartı (tek eksen, grafik başına tek ölçü; dataviz kuralları), cihaz listesinde bellek eğilim çizgisi.
- Demo cihazları geçmişi doldurur (6 saat).

**Kapsam dışı:** kalıcı zaman serisi veritabanı, CPU ölçümü (ajan henüz göndermiyor).

**Bitti sayılır:** Birim testi; panel görüntüsü; 48 cihazlı demoda sunucu belleği ölçülür (x86).
