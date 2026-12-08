# 04 — Ajanın filo sunucusuna bağlanması

**Amaç:** Var olan çekme ajanı (`edgeslot agent`) filo sunucusuna kaydolur, her turda imzalı nabız atar ve sunucudan gelen istenen durumu (kanal, sabit sürümler) uygular. Yalnız giden bağlantı.

**Oku:** crates/edgeslot-tool/src/agent.rs, http.rs; docs/FLEET.md.

**Yapılacaklar**
- `edgeslot agent --fleet <url> --enroll-token <t>`: ilk turda anahtar üret (/etc/edgeslot/device.key, 600), kaydol, kimliği sakla; sonraki turlarda yalnız imzalı istek.
- Nabız gövdesi edgeslotd'nin run.json/list çıktısından; mevcut rapor (`report_to`) korunur.
- Yanıttaki kanal/sürüm sabitleme ajanın `want`'ına girer; sunucuya ulaşılamazsa son bilinen durumla devam.
- Uçtan uca test: sunucu + 3 ajan (aynı süreçte değil, ikililer) kayıt + nabız + kanal değişimi.

**Bitti sayılır:** Test yeşil; FLEET.md'de ajan akışı.

**Kapsam dışı:** Aşamalı dağıtım motoru (Faz 19).
