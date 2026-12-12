# 01 — Geçmiş anlık görüntüsü akışla yazılsın

**Amaç:** faz-27/01 ölçümü: 10k cihazda anlık görüntü sırasında bellek tepesi ~2 × 294 MB (kodlanmış tampon + `seal` kopyası). Küçük sunucuda (1–2 GB) bu tepe tehlikeli.

**Oku:** crates/edgeslot-fleet/src/{history.rs (`snapshot`, `save_history`, `seal`), metrics.rs (`encode`)}, examples/history_size.rs, scripts/history_load.py.

**Yapılacaklar**
- Anlık görüntü geçici dosyaya parça parça yazılır (tamponlu yazıcı, sağlama toplamı akışta hesaplanır), sonra atomik yeniden adlandırma; bellekte tek parça kalır.
- Yedekteki `history_bytes` aynı biçimi üretir (eski dosyalar okunur: biçim değişmez ya da sürüm alanıyla).
- history_load.py: yazım sırasında RSS tepesi ve bitişteki RSS ayrı raporlanır.
- Test: eski ve yeni yoldan yazılan dosya aynı veriyi geri yükler.

**Kapsam dışı:** Geçmişin sıkıştırılması, ayrı süreçte yazım.

**Bitti sayılır:** 10k cihazda yazım sırasındaki RSS tepesi bitişteki RSS'in en fazla %20 üstünde (x86); testler yeşil.
