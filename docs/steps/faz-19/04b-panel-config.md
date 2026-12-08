# 04b — Panelde yapılandırma

**Amaç:** 04a'daki config setlerini panelden yönetmek: yatırımcı demosunda "uzaktan yapılandırma" görünür olsun.

**Oku:** docs/FLEET.md (Configuration), crates/edgeslot-fleet/src/configs.rs, web/app.js (rolloutsView örüntüsü).

**Yapılacaklar**
- "Config" sayfası: liste (eklenti/dosya, seçici, revizyon, uygulandı/bekliyor/başarısız sayıları), yeni set formu.
- Ayrıntı: düzenleyici (metin), not, kaydet → yeni revizyon; revizyon geçmişi + iki revizyon arasında satır farkı; "bu revizyona geri al"; cihaz tablosu (durum, revizyon, hata).
- Demo kipinde simüle cihazlar config'e yanıt verir (uygulandı; bir cihaz "failed").
- panel_shots.js'e config sayfası.

**Kapsam dışı:** seçici değiştirme, silinen setin cihazdan kaldırılması.

**Bitti sayılır:** Ekran görüntüleri; konsol hatası yok.
