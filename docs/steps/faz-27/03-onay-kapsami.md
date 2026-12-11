# 03 — Dört gözün kapsamı: yapılandırma ve eylemler

**Amaç:** faz-26/03 yalnız yayınları onaya bağladı. Uzaktan yapılandırma (çoğu zaman parolalar) ve uzaktan eylemler (yeniden başlatma) da cihazı değiştirir.

**Oku:** crates/edgeslot-fleet/src/{configs.rs, actions.rs, rollouts.rs (`decide`)}, web/app.js.

**Yapılacaklar**
- `--require-approval` açıkken yeni yapılandırma revizyonu `proposed` doğar, cihazlara gitmez; onay/ret yayınlardaki kuralla (öneren dışında admin).
- Eylemler: yalnız birden çok cihaza giden eylem onaya bağlı (tek cihazlı yeniden başlatma acil iştir); kararı DECISIONS'a yaz.
- Ortak onay yardımcısı (rollouts.rs'teki `decide` mantığı tek yerde); panel düğmeleri; testler.

**Kapsam dışı:** Çok aşamalı onay zincirleri, onaycı grupları.

**Bitti sayılır:** Testler yeşil; panelde ve FLEET.md'de görünür.
