# 03 — Yayın için iki kişi onayı

**Amaç:** Yatırımcı/kurumsal beklenti: bir operatör yayını önerir, başka bir yönetici onaylamadan başlamaz (isteğe bağlı ayar).

**Oku:** crates/edgeslot-fleet/src/{rollouts.rs, users.rs, settings.rs varsa}, web/app.js (yayın sayfası).

**Yapılacaklar**
- Sunucu ayarı `rollout_approval` (kapalı varsayılan). Açıkken yeni yayın `proposed` durumunda doğar.
- `POST /rollouts/<id>/approve` (admin, öneren kişi olamaz) ve `reject`; olaylar yazılır.
- Panel: onay bekleyen yayınlar, onayla/reddet düğmeleri.
- Birim testi: kendi önerisini onaylayamama, onaysız başlamama.

**Kapsam dışı:** Yapılandırma ve eylemler için onay (sonraki faz).

**Bitti sayılır:** Testler yeşil; panelde ve FLEET.md'de görünür.
