# 03 — Büyük filo paneli

**Amaç:** 10 000 cihazda panel her sayfada tam listeyi (3,3 MB / 5 s) çekmesin.

**Oku:** crates/edgeslot-fleet/web/app.js (overview, devices, groups, rollouts, activity sayfalarının `/devices` kullanımı), devices.rs (summary, liste).

**Yapılacaklar**
- Sunucu: genel bakış için dikkat isteyen cihazlar (`state=problem|offline`, limitli) ve sayılar özetten; cihaz listesi sunucu tarafında süzme + sıralama + sayfalama (durum sırası, ad).
- Panel: cihaz sayfası sayfalı (sayfa başına 100), diğer sayfalar yalnız ihtiyaç duyduğunu ister.
- fleet_scale.py ile panel yükü yeniden ölçülür.

**Kapsam dışı:** Çok sunuculu kurulum, harici veritabanı.

**Bitti sayılır:** 10 000 cihazda açık panel başına istek boyutu < 200 KB/5 s; nabız p99 (panel açıkken) < 20 ms (x86).
