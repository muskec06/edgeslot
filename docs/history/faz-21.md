# Faz 21 — eski devir notları

### faz-21/01-cihaz-metrikleri — tamam (cbd2b92)
- Ne var: edgeslot-fleet metrics.rs (Metrics: record, view, trend, forget; 6 sa/60 s + 24 sa/300 s halka, 16 baytlık nokta); nabızda kayıt; `GET /devices/<id>/metrics?span=1h|6h|24h`, listede `mem_trend`; demo 6 saat geriye doldurur, belleği dalgalı; panelde cihaz sayfasında "Metrics" kartı (bellek çizgisi, aralık başına yeniden başlatma çubukları, ipucu), listede bellek eğilim çizgisi
- Sonraki adımın kullanacağı: `App::metrics` (nabız gövdesinden; yeni alan eklenirse `Point`'e)
- Çalıştır: `cargo test -p edgeslot-fleet --lib metrics`
- Ölçüm (x86): demo 48 cihazda sunucu RSS açılışta 4,5 MB, panel turundan sonra 9,3 MB; tahmin 5000 cihaz × ~10 KB ≈ 52 MB metrik (ölçülmedi → faz-21/04)
- Karar: D-148
- Açık/sorun: nabız gecikmesi ve CPU yok (ajan göndermiyor); sunucu yeniden başlayınca metrikler boş
