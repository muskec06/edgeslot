# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-19/01-surumler
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-08-faz-18-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM), Faz 12 (2026-12-07, x86 + aarch64 bulut VM), Faz 13 (2026-12-07, x86 + aarch64 bulut VM), Faz 14 (2026-12-07, x86 + aarch64 bulut VM), Faz 15 (2026-12-08, x86 + aarch64 bulut VM), Faz 16 (2026-12-08, x86 + aarch64 bulut VM), Faz 17 (2026-12-08, x86 + aarch64 bulut VM), Faz 18 (2026-12-08, x86)

## Fazlar

| Faz | Ad | Adım | Durum |
| --- | --- | --- | --- |
| 0 | Çekirdek kanıtı | 7 | tamam |
| 1 | Gerçek kart, gerçek protokol | 11 | tamam (sanal; kart ölçülmedi) |
| 2 | Paket ve güncelleme | 7 | tamam (sanal; kart ölçülmedi) |
| 3 | Yayın | 6 | tamam (sanal; yayın yapılmadı, D-062) |
| 4 | Depo, sanal kart v2, Docker içe aktarma | 9 | tamam (sanal; kart ölçülmedi) |
| 5 | glibc/podman imajları, ajan belleği, gerçek init | 6 | tamam (sanal; kart ölçülmedi) |
| 6 | Fark güncellemesi, OCI ajanı, durum raporu, import eksikleri | 7 | tamam (sanal; kart ölçülmedi) |
| 7 | İmaj düzeni, düşük port, OCI farkı | 9 | tamam (sanal; kart ölçülmedi) |
| 8 | İmaj görünümü, import denemesi, pull farkı, ARM öykünmesi | 6 | tamam (sanal + ARM öykünme/VM; kart ölçülmedi) |
| 9 | Paket bağları, kök olmayan görünüm, yerel ARM ölçümü, config yardımı | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 10 | Başlatma sırası, compose, ayrı kullanıcı, veri bağlama | 6 | tamam (x86; kart ölçülmedi) |
| 11 | Compose adları, kök olmayan /dev, giriş betiği env, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 12 | Hazır işareti, AppArmor profili, gerçek compose, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 13 | Compose podman yolu, giriş betiği kurulumu, devices, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 14 | Container soket izni, bağlı dosyalar, imaj çekme sınırı, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 15 | Container yolunda aygıt, motor soketi grubu, önbellek budama, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 16 | Geçici klasörler, compose env_file/user, bellek sınırı, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 17 | Compose değişkenleri, secrets/configs, yerel sınır cgroup v2, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 18 | Filo sunucusu, cihaz kaydı, web paneli | 6 | tamam (x86; kart ölçülmedi) |
| 19 | OTA ve uzaktan yapılandırma | 6 | aktif (kapı: devam, D-139) |

## Faz 19

**OTA ve uzaktan yapılandırma (kapı kararı: devam, D-139). Sunucu depo indeksini okur, dalgalı dağıtım + otomatik durdurma/geri alma, panelde dağıtımlar, imzalı config, gruplar/denetim izi. Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-surumler](steps/faz-19/01-surumler.md) | bekliyor |  |
| [02-dagitim-motoru](steps/faz-19/02-dagitim-motoru.md) | bekliyor |  |
| [03-panel-dagitim](steps/faz-19/03-panel-dagitim.md) | bekliyor |  |
| [04-uzaktan-config](steps/faz-19/04-uzaktan-config.md) | bekliyor |  |
| [05-denetim-gruplar](steps/faz-19/05-denetim-gruplar.md) | bekliyor |  |
| [06-faz19-kapisi](steps/faz-19/06-faz19-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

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

### faz-18/06-faz18-kapisi — tamam (bu commit)
- Ne var: scripts/gate_faz18.py (enroll, offline, channel, security, memory, panel, units) 7/7; results/2026-12-08-gate-faz18.json; docs/steps/faz-19/01..06; faz raporu
- Sonraki adımın kullanacağı: D-139; edgeslot-tool kütüphanesi (`fetch::read_index`, `Index`) sunucuya bağımlılık olarak
- Çalıştır: `python3 scripts/gate_faz18.py --out results/<tarih>-gate-faz18.json`
- Ölçüm (x86 kapsayıcı): 20 ajan 2,2 s'de bildirdi; çevrimdışı 6,9 s (nabız 2 s); kanal 1,4 s; sunucu RSS 4,3 MB. Kart: ölçülmedi
- Karar: D-139 (kapı: devam, otomatik — D-137)
