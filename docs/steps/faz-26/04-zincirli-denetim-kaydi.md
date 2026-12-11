# 04 — Değiştirilemezliği sınanabilen denetim kaydı

**Amaç:** Olay/denetim kaydı dışa aktarımı hash zinciriyle: her satır öncekinin özetini taşır; aradan satır silinmesi veya değişmesi doğrulamada yakalanır.

**Oku:** crates/edgeslot-fleet/src/store.rs (event), olay dışa aktarma uç noktası.

**Yapılacaklar**
- Olay kaydına `prev` (SHA-256) alanı; eski kayıtlar zincirin başı sayılır.
- `GET /events/export` zinciri ve sunucu imzalı son özeti versin.
- `edgeslot-tool fleet verify-events <dosya>` doğrulayıcı.
- Test: bir satır değişince/silinince doğrulama düşer.

**Kapsam dışı:** Dış zaman damgası hizmeti.

**Bitti sayılır:** Testler yeşil; FLEET.md ve SECURITY.md güncel.
