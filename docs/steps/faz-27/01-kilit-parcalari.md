# 01 — Geçmiş kodlamasında daha kısa kilit

**Amaç:** faz-26/01 açığı: SCHED_IDLE ile yazarken p99 10,9 ms, sessiz 1,0 ms (x86); kalan ≈ en uzun kilit tutma (≤9 ms). Hedef ≤2× sessiz.

**Oku:** crates/edgeslot-fleet/src/{metrics.rs (`encode`), history.rs (`CHUNK`)}, scripts/history_load.py.

**Yapılacaklar**
- `CHUNK` 256 → 64/32 ile ölç (examples/history_size.rs parça karşılaştırması + history_load.py); yazım süresi ve kilit tutma birlikte raporlansın.
- Gerekirse halka kopyası kilit dışında: kilit altında yalnız `Arc`/kopya al, kodlamayı dışarıda yap.
- Sonuç results/<tarih>-fleet-history-load-3.json; FLEET.md.

**Kapsam dışı:** Geçmiş biçimi değişikliği.

**Bitti sayılır:** Yazarken p99 ≤2× sessiz (x86) ya da ölçümle gerekçe.
