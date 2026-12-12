# 01 — Yedek ve geçmiş indirmesi akışla

**Amaç:** faz-28/01 anlık görüntüyü akışla yazdı, ama yedek (`backup.rs`) ve `GET /api/v1/backup` geçmişi hâlâ `history_bytes()` ile bellekte kuruyor: 10k cihazda ~200 MB ek tepe. Yedek alınırken bellek tepesi anlık görüntüyle aynı düzeye insin.

**Oku:** crates/edgeslot-fleet/src/{history.rs (`write_snapshot`, `history_bytes`), backup.rs, api.rs (`backup` yolu)}, metrics.rs (`encode_to`, `Spill`).

**Yapılacaklar**
- Yedek dosyası geçmişi `encode_to` ile parça parça yazar (sağlama akışta); HTTP yanıtı geçici dosyadan akıtılır ya da parçalı aktarım kullanılır.
- `history_bytes()` yalnız testlerde kalır veya kaldırılır.
- Ölçüm: history_load.py'ye "yedek alınırken RSS tepesi" (10k + 10k, x86).
- Test: akışla alınan yedek geri yüklenince geçmiş aynı.

**Kapsam dışı:** Yedeğin sıkıştırılması, artımlı yedek.

**Bitti sayılır:** 10k cihazda yedek sırasındaki RSS tepesi sessiz tepenin en fazla %20 üstünde (x86); testler yeşil.
