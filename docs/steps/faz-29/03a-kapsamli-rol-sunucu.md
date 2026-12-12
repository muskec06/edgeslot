# 03a — Etiket kapsamlı roller: sunucu

**Amaç:** Kurumsal müşteride her saha ekibi yalnız kendi cihazlarını yönetir. Kullanıcıya ve API anahtarına isteğe bağlı etiket kapsamı (`site=izmir`); sunucu tarafında zorlama. (03 ikiye bölündü: panel ve kalan yüzeyler 03b.)

**Oku:** crates/edgeslot-fleet/src/{users.rs, api.rs (`Caller`, `handle`), devices.rs (`list`, `summary`), rollouts.rs, configs.rs, actions.rs}.

**Yapılacaklar**
- Kullanıcı/anahtar kaydına `scope`; boşsa tüm filo. Admin kapsamsız (400).
- Kapsamlı çağıran: cihaz listesi, adları, özeti yalnız kapsamdakiler; kapsam dışı cihaz 404; yayın/yapılandırma/toplu eylem seçicisi kapsamı içermek zorunda (403); listeler süzülür; bilinmeyen yol kapalı (403).
- API (`scope` alanı) ve CLI (`--scope`); olay kaydı.
- Test: kapsamlı operatör başka sahadaki cihazı göremez, ona eylem gönderemez, kapsamı aşan yayın öneremez.

**Kapsam dışı:** Panel, olaylar/uyarılar/gruplar/bakım pencereleri/geçmişin kapsamlı hâli (03b), birden çok kapsam, SSO.

**Bitti sayılır:** Testler yeşil; gerçek HTTP'de kapsamlı operatörle kapsam dışı istekler reddedilir.
