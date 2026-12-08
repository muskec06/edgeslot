# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-19/04b-panel-config
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-08-faz-19-ara-1.md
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
| [01-surumler](steps/faz-19/01-surumler.md) | tamam | (7fde928) |
| [02-dagitim-motoru](steps/faz-19/02-dagitim-motoru.md) | tamam | (6967bf3) |
| [03-panel-dagitim](steps/faz-19/03-panel-dagitim.md) | tamam | (68c23c0) |
| [04a-uzaktan-config](steps/faz-19/04a-uzaktan-config.md) | tamam | (bu commit) |
| [04b-panel-config](steps/faz-19/04b-panel-config.md) | bekliyor |  |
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

### faz-19/02-dagitim-motoru — tamam (6967bf3)
- Ne var: edgeslot-fleet rollouts.rs (`Rollout`, `Target`, `plan()`, `App::create_rollout|rollouts_tick|rollout_api`): dalgalar (ring=canary önce), soak/restarts/timeout ölçütü, `max_failures`'ta durdurma + önceki sürüme pin, bitince başarısızları geri pin; API (preview, create, list, get, pause/resume/abort/rollback); FLEET.md "Rollouts"
- Sonraki adımın kullanacağı: `/api/v1/rollouts*`; demo cihazları pin'e henüz tepki vermiyor (03'te)
- Çalıştır: `cargo test -p edgeslot-fleet rollouts`
- Karar: kapanan dağıtımda cihazlar yeni sürüme pinli kalır (sonraki dağıtım pin'i değiştirir); eşik altı başarısızlık dalgayı bekletmez

### faz-19/03-panel-dagitim — tamam (68c23c0)
- Ne var: web/app.js (rolloutsView, newRolloutView, rolloutView: dalga çizelgesi, cihaz ızgarası, eylemler, günlük), app.css; demo.rs (Fleet::beat, Sim::follow: pin'e uyar, BAD=modbus-reader 1.5.0 çöker → cihazda geri alır), demo repoya mqtt-bridge 2.2.0
- Sonraki adımın kullanacağı: `#/rollouts[/new|/<id>]`, demo `enroll()+Fleet::beat()` elle saatle test edilebilir
- Çalıştır: `edgeslot-fleet serve --data D --demo 24` → Rollouts → New; `node scripts/panel_shots.js <url> <token> <out>` (~2 dk)
- Ölçüm: demo 24 cihaz, kötü sürüm kanaryada ~15 s'de durup geri alındı; iyi sürüm dalga dalga (x86). Görüntüler results/panel/2026-12-08-*rollout*.png; konsol hatası yok
- Açık/sorun: aarch64 edgeslot-fleet 1.36 MB (18/05'te 766 KB; muhtemelen 19/01'deki edgeslot-tool bağımlılığıyla büyüdü, incelenmedi)

### faz-19/04a-uzaktan-config — tamam (bu commit)
- Ne var: edgeslot-fleet configs.rs (ConfigSet, Revision, effective, for_heartbeat, config_api), api.rs server_key (`<data>/server.key`); sign.rs config_text/sign_config/verify_config; edgeslot-tool fleet.rs apply_configs, trusted_server_key; supervisor.rs copy_config + config.stamp ile yeniden başlatma
- Sonraki adımın kullanacağı: `GET/POST /api/v1/configs`, `GET /configs/<id>` (revisions, devices[state]), `POST /configs/<id>/revisions|rollback`, `DELETE`
- Çalıştır: `cargo test -p edgeslot-tool --test fleet; cargo test -p edgeslotd --test live_update`
- Karar: D-140 (imzalı config, TOFU sunucu anahtarı, yalnız artan revizyon, slot/.config → work/config)
- Açık/sorun: silinen set cihazda kalır; uygulanan config'in eklentiyi çökertmesi henüz "failed" sayılmıyor (yalnız yazma/imza hatası)
