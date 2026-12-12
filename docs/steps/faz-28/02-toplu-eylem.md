# 02 — Toplu eylem (onaylı)

**Amaç:** Bugün eylemler (eklenti yeniden başlatma, cihaz yeniden başlatma) yalnız tek cihaza gidiyor; filoda bir grubu yeniden başlatmak için tek tek tıklanıyor. D-185 toplu yol olmadığı için onayı eylemlere yaymadı.

**Oku:** crates/edgeslot-fleet/src/{actions.rs, approval.rs, devices.rs (`matches`/seçici)}, web/app.js (cihaz listesi).

**Yapılacaklar**
- `POST /api/v1/actions` seçiciyle (`selector` + `kind` + ayrıntı) birden çok cihaza: bir toplu kayıt + cihaz başına eylem; bakım penceresine uyar.
- `--require-approval` açıkken toplu eylem `proposed` doğar; onay/ret approval.rs kuralıyla. Tek cihazlık eylem onaysız kalır (D-185).
- Panel: cihaz listesinde seçim + "N cihazda çalıştır"; toplu kaydın ilerlemesi.
- Testler: onaysız gitmez, öneren onaylayamaz, onayda her cihaza bir eylem.

**Kapsam dışı:** Zamanlanmış eylemler, dalgalı (yayın gibi) eylemler.

**Bitti sayılır:** Testler yeşil; FLEET.md ve panelde görünür; D-185'e ek karar.
