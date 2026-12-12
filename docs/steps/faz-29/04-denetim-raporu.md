# 04 — Denetim raporu (uyum dışa aktarımı)

**Amaç:** Denetçi ve müşteri "kim neyi önerdi, kim onayladı, ne kadar bekledi" sorusunu tek belgede ister. Olay kaydı zincirli ve imzalı (Faz 26–27) ama okunur bir rapor yok.

**Oku:** crates/edgeslot-fleet/src/{store.rs (olaylar), approval.rs, api.rs (`events/export`)}, crates/edgeslot-tool/src/audit.rs.

**Yapılacaklar**
- `GET /api/v1/audit/report?from=&to=` (admin): dönemdeki öneri/onay/ret çiftleri (tür, konu, öneren, karar veren, bekleme süresi), dört göz ihlali sayısı (olmamalı), giriş başarısızlıkları, sabitleme durumu; JSON ve CSV.
- Rapor, imzalı dışa aktarımın baş özetini (son olayın hash'i, sayı) içerir; `edgeslot verify-events` ile aynı dönem doğrulanabilir.
- Panel: Activity → "Audit report" indirme.
- Test: bilinen olay dizisinden rapor alanları.

**Kapsam dışı:** PDF, zamanlanmış e-posta raporu (dış hizmet).

**Bitti sayılır:** Testler yeşil; rapordaki baş, aynı anda alınan dışa aktarımla eşleşir.
