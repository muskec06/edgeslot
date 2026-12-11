# 01 — Geçmiş yazılırken nabız gecikmesi

**Amaç:** faz-25/03 açığı: geçmiş yazılırken nabız p99'u 1.9 → 26.3 ms (x86, 10k cihaz). Kilit tutma ≤9 ms; kaynak (CPU mu, fsync mi) ayrılmadı.

**Oku:** crates/edgeslot-fleet/src/{history.rs, store.rs}, scripts/history_load.py.

**Yapılacaklar**
- history_load.py'ye ayrıştırma koşuları: fsync kapalı (yalnızca ölçüm bayrağı), yazıcı iş parçacığı düşük öncelikte (nice/SCHED_IDLE), varsayılan 300 s aralık.
- Kaynağı bul; en ucuz çareyi uygula (ör. yazıcıyı düşük öncelik + parça parça fsync).
- Sonuç results/<tarih>-fleet-history-load-2.json; FLEET.md güncelle.

**Kapsam dışı:** Geçmiş biçimini değiştirmek, ayrı süreç.

**Bitti sayılır:** Yazarken p99 ≤ 2× sessiz p99 (x86) ya da neden mümkün olmadığı ölçümle yazılı.
