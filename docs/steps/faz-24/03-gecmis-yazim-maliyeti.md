# 03 — Geçmiş dosyasının yazım maliyeti

**Amaç:** history.bin'in 10 000 cihazlık filoda günde ~57 GB yazmasını ve kodlama sırasında nabızları bekletmesini azaltmak (faz-23/05 açığı).

**Oku:** crates/edgeslot-fleet/src/history.rs, metrics.rs (`encode`), results/2026-12-10-fleet-history-file.json.

**Yapılacaklar**
- Kodlama sırasında metrik kilidinin tutulma süresini ölç (10 000 cihaz, nabız yükü altında p99).
- Boş (NaN) dilimleri ve değişmeyen cihazları yazmayan sıkı biçim (biçim 2; biçim 1 okunmaya devam eder) veya cihaz başına parça kopyalama ile kilit süresini kısaltma; ölçüme göre seç.
- `--history-every` varsayılanını ölçüme göre gözden geçir.

**Kapsam dışı:** Zaman serisi veritabanı; 24 saatten uzun saklama.

**Bitti sayılır:** Önce/sonra dosya boyutu, yazma süresi ve kilit süresi (x86); eski dosya yeni sürümle açılır.
