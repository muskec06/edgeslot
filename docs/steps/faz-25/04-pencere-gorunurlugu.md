# 04 — Bakım penceresi görünürlüğü ve bekleme sınırı

**Amaç:** faz-24/04 açıkları: penceresi hiç açılmayan cihaz dalgayı süresiz bekletiyor, cihaz sayfası pencereyi göstermiyor.

**Oku:** crates/edgeslot-fleet/src/{windows.rs, rollouts.rs}, web/app.js (cihaz ve yayın sayfaları).

**Yapılacaklar**
- Yayına isteğe bağlı `window_wait` (saniye): bu sürede penceresi açılmayan hedef `skipped` olur (başarısızlık sayılmaz), olay yazılır.
- Cihaz sayfası: onu seçen pencereler, şimdi açık mı, ne zaman açılır; yapılandırma sayfasında pencere yüzünden bekleyenler `waiting_window` olarak görünür.
- Birim testi (sahte saat) ve panel denetimi.

**Kapsam dışı:** Takvim istisnaları (tatiller), yaz saati.

**Bitti sayılır:** Testler yeşil; panelde ve FLEET.md'de görünür.
