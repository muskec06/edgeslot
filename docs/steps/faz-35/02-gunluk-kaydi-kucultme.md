# 02 — Geçmiş günlük kaydını küçültmek

**Amaç:** Cihaz günleri (faz-33/03) her günlük kaydına tüm 35 günü yazıyor: 10 000 cihazda kayıt başına +310 KB (x86). Yalnız değişen günler yazılmalı.

**Oku:** crates/edgeslot-fleet/src/devdays.rs (`put`, `read`), history.rs (günlük kaydı, `merge`).

**Yapılacaklar**
- Günlük kaydına yalnız `from` gününden bu yana değişen cihaz günleri (çoğunlukla bugünün tek günü); `merge` aynı kalır.
- history.bin biçim 5 gerekiyorsa `DATA_FORMAT` artışı (D-218) ve eski biçim okuma testi.
- Ölçüm: examples/device_days ile kayıt boyutu ve süresi; hedef ≤ 40 KB / kayıt (10k cihaz, x86).

**Kapsam dışı:** Anlık görüntü biçimini değiştirmek.

**Bitti sayılır:** Testler yeşil; ölçüm results/'a.
