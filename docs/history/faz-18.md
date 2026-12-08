# Faz 18 — Filo sunucusu, cihaz kaydı, web paneli

## Faz 18

**Ürün yönü (D-137): filo yönetimi. Bu faz: `edgeslot-fleet` sunucusu (D-138), Ed25519 cihaz kaydı + imzalı nabız, ajanın sunucuya bağlanması, gömülü web paneli. Sonra Faz 19 OTA + uzaktan config, Faz 20 ürün cilası + demo. Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-18/01-kapsam.md) | tamam | (9a1b1ac) |
| [02-filo-sunucusu](steps/faz-18/02-filo-sunucusu.md) | tamam | (6061dcf) |
| [03-cihaz-kaydi](steps/faz-18/03-cihaz-kaydi.md) | tamam | (7547c0f) |
| [04-ajan-filo](steps/faz-18/04-ajan-filo.md) | tamam | (cb63616) |
| [05-panel](steps/faz-18/05-panel.md) | tamam | (eb7cc75) |
| [06-faz18-kapisi](steps/faz-18/06-faz18-kapisi.md) | tamam | (365b0f6) |


## Eski devir notları

### faz-18/01-kapsam — tamam (9a1b1ac)
- Ne var: yön değişimi D-137 (ürün = filo yönetimi: kayıt, izleme, OTA, uzaktan config, panel, demo), D-138 (edgeslot-fleet teknik seçimleri); PROJECT §8 "Ürün yönü" (Faz 18–20); docs/steps/faz-18/02..06 yeniden yazıldı (eski Docker/sınır taslağı silindi, Delegate düzeltmesi Faz 20 kurulum adımına)
- Sonraki adımın kullanacağı: D-138 (std HTTP, JSON deposu, gömülü panel, Ed25519 cihaz anahtarı)
- Karar: D-137, D-138
- Açık/sorun: install.sh birimi `Delegate=` vermiyor (Faz 20 tek satır kurulum adımı)

### faz-18/02-filo-sunucusu — tamam (6061dcf)
- Ne var: crates/edgeslot-fleet (`serve`, `admin token`); http.rs (std HTTP/1.1, iş parçacığı havuzu, keep-alive, başlık 16 KiB/gövde 1 MiB, chunked 411), store.rs (`Store`/`Tx`/`Record`: kayıt başına JSON + atomik yazma, events.jsonl), api.rs (`App::handle`, operatör jetonu Bearer/`esf_session` çerezi, /healthz, /api/v1/info|events|tokens); docs/FLEET.md; check.sh dört hedefte derliyor
- Sonraki adımın kullanacağı: `Record` trait'i (devices/enroll için yeni tablo), `App::operator_api`, `Tx::event(kind, device, actor, msg)`
- Çalıştır: `edgeslot-fleet admin token --data D` → `edgeslot-fleet serve --data D`
- Ölçüm (x86 kapsayıcı, musl, boşta): RSS 664 kB; aarch64 ikili 542 KB. Kart: ölçülmedi

### faz-18/03-cihaz-kaydi — tamam (7547c0f)
- Ne var: edgeslot-fleet devices.rs (`App::enroll`, `device_auth`, `heartbeat`, `tick`, `summary`, `device_api`), store.rs (`Device`, `EnrollToken`, `Live`, replay `seen`); sign.rs `request_text`/`verify_request`/`Signer::sign_request|public_hex` (ayrı alan dizgisi); FLEET.md uç nokta tablosu
- Sonraki adımın kullanacağı: imza başlıkları `X-Edgeslot-Device|Time|Signature`, `POST /api/v1/enroll`, `POST /api/v1/devices/<id>/heartbeat` (yanıt: channel, pins, labels)
- Çalıştır: `cargo test -p edgeslot-fleet`
- Karar: çevrimdışı = 3 kaçırılan nabız (en az 2 s aralık); cihaz kaydı değişince veya dakikada bir diske; aynı anahtarla yeniden kayıt aynı cihaz

### faz-18/04-ajan-filo — tamam (cb63616)
- Ne var: edgeslot-tool fleet.rs (`Fleet::new|enroll|heartbeat`, `Desired`, `device_key`), agent.rs (`pins`, `heartbeat_body`), `agent --fleet --enroll-token --device-key`; imzaya nonce eklendi (`X-Edgeslot-Nonce`, tekrar koruması cihaz+nonce); sorunlu eklenti = failed/backoff; tests/fleet.rs (3 cihaz: kayıt, kanal, pin ile geri sürüm, sunucu yokken son durum, unutulunca yeniden kayıt, iptal 403)
- Sonraki adımın kullanacağı: operatör API'si (/api/v1/summary, devices, events, enroll-tokens), `esf_session` çerezi
- Çalıştır: `cargo test -p edgeslot-tool --test fleet`
- Ara rapor: docs/reports/2026-12-08-faz-18-ara-1.md

### faz-18/05-panel — tamam (eb7cc75)
- Ne var: edgeslot-fleet web/ (index.html, app.css, app.js: genel bakış, cihazlar, cihaz ayrıntısı, kayıt jetonları, etkinlik; koyu/açık tema), web.rs (gömülü dosyalar, sıkı CSP), api.rs (`POST/DELETE /api/v1/session` çerez, CSRF başlığı `X-Edgeslot-Panel`), devices.rs (`/api/v1/history`, 30 s örnek), demo.rs (`serve --demo N`: imzalı yoldan simüle cihazlar + 6 saat simüle geçmiş, panelde afiş); scripts/panel_shots.js; results/panel/*.png
- Sonraki adımın kullanacağı: `serve --demo`, `node scripts/panel_shots.js`, `/api/v1/summary|history`
- Çalıştır: `edgeslot-fleet admin token --data D; edgeslot-fleet serve --data D --demo 24` → http://127.0.0.1:8640
- Ölçüm: aarch64 edgeslot-fleet 766 KB (panel gömülü). Kart: ölçülmedi

### faz-18/06-faz18-kapisi — tamam (365b0f6)
- Ne var: scripts/gate_faz18.py (enroll, offline, channel, security, memory, panel, units) 7/7; results/2026-12-08-gate-faz18.json; docs/steps/faz-19/01..06; faz raporu
- Sonraki adımın kullanacağı: D-139; edgeslot-tool kütüphanesi (`fetch::read_index`, `Index`) sunucuya bağımlılık olarak
- Çalıştır: `python3 scripts/gate_faz18.py --out results/<tarih>-gate-faz18.json`
- Ölçüm (x86 kapsayıcı): 20 ajan 2,2 s'de bildirdi; çevrimdışı 6,9 s (nabız 2 s); kanal 1,4 s; sunucu RSS 4,3 MB. Kart: ölçülmedi
- Karar: D-139 (kapı: devam, otomatik — D-137)

