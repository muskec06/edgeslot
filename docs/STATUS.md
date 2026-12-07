# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-13/05-arm-yerel-faz13
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-07-faz-13-ara-1.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM), Faz 12 (2026-12-07, x86 + aarch64 bulut VM)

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
| 13 | Compose podman yolu, giriş betiği kurulumu, devices, ARM ölçümü | 6 | aktif (D-119) |

## Faz 13

**Compose'ta podman yolu, giriş betiği kurulumu, `devices`, ARM ölçümü (D-119). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-13/01-kapsam.md) | tamam | (10d45ef) |
| [02-compose-container](steps/faz-13/02-compose-container.md) | tamam | (d6e69ea) |
| [03-giris-betigi-kurulumu](steps/faz-13/03-giris-betigi-kurulumu.md) | tamam | (c1e73b3) |
| [04-devices](steps/faz-13/04-devices.md) | tamam | (bu commit) |
| [05-arm-yerel-faz13](steps/faz-13/05-arm-yerel-faz13.md) | bekliyor |  |
| [06-faz13-kapisi](steps/faz-13/06-faz13-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-13/02-compose-container — tamam (d6e69ea)
- Ne var: compose.rs `import_each` yorumlanan hatada `base.container` ile yeniden dener; import.rs `container_package` env/volume/entrypoint/cmd/after/ready_port/hosts; container-run `--volume`, `--entrypoint`, `--add-host`; import-compose `--container`, `--engine-socket`; compose_survey.py `--container`
- Sonraki adımın kullanacağı: `import-compose --container <container-run>`; results/2026-12-07-compose-survey-container.json
- Çalıştır: `sudo python3 scripts/compose_survey.py --container --secs 90 --out results/<ad>.json` (podman API soketi gerekir)
- Ölçüm (x86 konteyner, podman 4.9.3): 6/6 aktarıldı, 4 çalışıyor; node-red 1880, grafana 3000 podman'dan; zigbee2mqtt adaptör yok (/dev/ttyACM0), influxdb 2.7 giriş betiği. Kart: ölçülmedi
- Karar: D-120
- Açık/sorun: grafana influxdb'yi after_timeout (60 s) kadar bekliyor; container'a bağlı dosya/klasör taşınmıyor

### faz-13/03-giris-betigi-kurulumu — tamam (c1e73b3)
- Ne var: import.rs Options `script_paths` (compose açar): volume altındaki betik yol varsayılanları [env]'e; `entry_scripts()`; betiğin okuduğu `DOCKER_*` değişkenleri için not; compose_survey.py `--mirror` (Docker Hub 429 için), daemon günlüğü, soket izni yığın başına
- Sonraki adımın kullanacağı: `Options.script_paths`; results/2026-12-07-compose-survey-script-paths.json
- Çalıştır: `sudo python3 scripts/compose_survey.py --container --mirror mirror.gcr.io --secs 90 --out results/<ad>.json`
- Ölçüm (x86 konteyner, podman): 6 servisten 5'i çalışıyor; influxdb 2.7 /health pass (kurulum yapılmamış: setup allowed), grafana 3000; zigbee2mqtt bu koşuda çekilemedi (mirror 429). Kart: ölçülmedi
- Karar: D-121
- Açık/sorun: Docker Hub anonim çekme sınırına takıldı (429); influx ilk kurulumu elle

### faz-13/04-devices — tamam (bu commit)
- Ne var: manifest.rs `Serial.at`, `serial_at_ok`, `MAX_SERIAL_AT`; supervisor.rs `DevNode`, `private_dev_mounts` (open_tree + move_mount), düğüm grubu ek grup; sandbox.rs `DEV_NODE_RIGHTS`; compose.rs `device()`; import.rs `Options.serial`, `serial_line`
- Sonraki adımın kullanacağı: `[needs] serial = [{ path, at }]`; compose `devices: - /dev/ttyUSB0:/dev/ttyACM0`
- Çalıştır: `cargo test -p edgeslotd --test devices a_serial_port_at`
- Ölçüm: yok (pty sahte arka uç, x86). Kart: ölçülmedi
- Karar: D-122 (fd değil, özel /dev'e düğüm; i2c/gpio not; container yolunda ret)
- Açık/sorun: kök olmayan çalışma zamanında düğümün grubu eklentiye eklenmez (konak kullanıcısı dialout'ta olmalı); USB tak/çıkar kapsam dışı
