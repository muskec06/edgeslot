# 03 — Etiket kapsamlı roller

**Amaç:** Kurumsal müşteride her saha ekibi yalnız kendi cihazlarını yönetir. Bugün bir operatör tüm filoyu görür ve değiştirir. Kullanıcıya ve API anahtarına isteğe bağlı etiket kapsamı (`site=izmir`) eklensin.

**Oku:** crates/edgeslot-fleet/src/{users.rs (`Role`, `required`, `Caller`), devices.rs (liste/özet), rollouts.rs, configs.rs, actions.rs (seçici), alerts.rs}, docs/FLEET.md "Users and roles".

**Yapılacaklar**
- Kullanıcı/anahtar kaydına `scope: {label: value}`; boşsa tüm filo (bugünkü davranış).
- Kapsamlı çağıran: cihaz listesi, özet, cihaz sayfası, eylemler yalnız kapsamdaki cihazlar; yayın/yapılandırma/toplu eylem seçicisi kapsamı içermek zorunda (yoksa 403); kapsam dışı cihaz 404.
- Admin kapsamsızdır (kullanıcı ve anahtar yönetimi tüm filo); kapsam değişikliği olay kaydına girer.
- Panel: kullanıcı formunda kapsam; üst çubukta kapsam etiketi.
- Test: kapsamlı operatör başka sahadaki cihazı göremez, ona eylem gönderemez, kapsamı aşan yayın öneremez.

**Kapsam dışı:** Birden çok kapsam (VEYA), kapsamlı admin, SSO grupları.

**Bitti sayılır:** Testler yeşil; gerçek HTTP'de kapsamlı operatörle kapsam dışı istekler reddedilir.
