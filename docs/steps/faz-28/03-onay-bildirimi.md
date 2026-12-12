# 03 — Bekleyen onaylar için bildirim

**Amaç:** Öneri (yayın, yapılandırma, toplu eylem) bekleyince ikinci admin bunu ancak paneli açınca görüyor.

**Oku:** crates/edgeslot-fleet/src/{alerts.rs (kural türleri, kuyruk), approval.rs}, web/app.js (üst çubuk, Uyarılar).

**Yapılacaklar**
- Yeni uyarı kuralı türü `approval`: bir öneri doğunca ve uzun süre (kuraldaki dakika) beklerse webhook; onay/ret ile kapanır.
- Panel: üst çubukta bekleyen onay sayısı, tıklayınca listesi.
- `/metrics`: `edgeslot_fleet_pending_approvals`.

**Kapsam dışı:** E-posta/SMS (dış hizmet → kullanıcıya sorulur).

**Bitti sayılır:** Testler yeşil; kural panelden kurulabiliyor; FLEET.md güncel.
