# 01 — Sahalar görünümü

**Amaç:** `--history-by site` ile site başına sayım var (faz-30/01) ama yalnız kapsamlı hesap kendi eğrisini görüyor. Yönetici ve yatırımcı demosu için sahaları yan yana karşılaştıran bir görünüm.

**Oku:** crates/edgeslot-fleet/src/devices.rs (`history_in`, `group_counts`, `GROUPS`), web/app.js (Overview, `ownHistory`).

**Yapılacaklar**
- `GET /api/v1/sites` (görüntüleyici+; kapsamlı hesap yalnız kendi değeri): `--history-by` etiketinin her değeri için cihaz/çevrimiçi/sorunlu sayısı, son 24 sa çevrimiçi oranı (geçmişten), en kötü 5 cihaz.
- Panelde "Sites" sayfası: değer başına küçük çoklu eğriler (aynı eksen, tek renk), oran ve sorunlu sayısına göre sıralama; satırdan o sahanın cihaz listesine geçiş.
- `--history-by` yoksa sayfa yerine nasıl açılacağını söyleyen boş durum.
- Test: üç site, birinde çevrimdışı cihaz → sıralama ve oranlar; kapsamlı hesap yalnız kendi sitesi.

**Kapsam dışı:** Saha haritası, saha başına SLA raporu.

**Bitti sayılır:** Testler yeşil; Playwright ekran görüntüsü (24 cihaz, 4 saha demo).
