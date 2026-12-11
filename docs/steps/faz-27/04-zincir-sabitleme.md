# 04 — Denetim zincirini dışarıda sabitlemek

**Amaç:** faz-26/04 kalıntısı: veri ve anahtar birlikte ele geçirilirse günlük yeniden yazılabilir; bunu yalnız dışarıda saklanan önceki bir özet yakalar. Bu özeti sunucu kendisi düzenli dışarı göndersin.

**Oku:** crates/edgeslot-fleet/src/{alerts.rs (webhook kuyruğu), api.rs (`events_export`)}, crates/edgeslot-tool/src/audit.rs.

**Yapılacaklar**
- `serve --audit-anchor-every <s>` (varsayılan kapalı): imzalı baş özeti `{count,last,time,signature}` bir webhook hedefine (mevcut alarm webhook altyapısı) ve standart çıktıya.
- `edgeslot verify-events FILE --anchor <özet.json>...`: dışa aktarım, verilen her özetteki satırı aynı konumda içermeli.
- Test: günlük yeniden yazılıp yeniden imzalanınca eski özetle yakalanır.

**Kapsam dışı:** Dış zaman damgası hizmeti (ücretli olabilir → kullanıcıya sorulur).

**Bitti sayılır:** Testler yeşil; FLEET.md ve SECURITY.md güncel.
