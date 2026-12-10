# 02 — Çalışma zamanı yayını ve panel görünümü

**Amaç:** Operatör çalışma zamanı sürümünü eklenti yayınları gibi kademeli (kanarya, dalga, hata eşiğinde durma) dağıtsın ve filodaki sürüm dağılımını görsün.

**Oku:** crates/edgeslot-fleet/src/rollouts.rs, releases.rs, web/app.js (rollouts, overview), 01'in devir notu.

**Yapılacaklar**
- Yayın hedefi "runtime" (paket adı yerine); dalgalar ve `max_failures` aynen; geri dönen cihaz başarısız sayılır ve yayın durur.
- Panel: genel bakışta çalışma zamanı sürüm dağılımı, cihaz sayfasında sürüm ve son güncelleme sonucu; yayın sayfasında runtime seçeneği.
- `GET /api/v1/devices?runtime=<sürüm>` süzgeci.

**Kapsam dışı:** Eklenti ve çalışma zamanının tek yayında birlikte dağıtılması.

**Bitti sayılır:** API testi (kanarya → dalga → durma); gerçek iki ajanla uçtan uca deneme (x86); panel görüntüsü.
