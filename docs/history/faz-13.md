# Faz 13

**Compose'ta podman yolu, giriş betiği kurulumu, `devices`, ARM ölçümü (D-119). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-13/01-kapsam.md) | tamam | (10d45ef) |
| [02-compose-container](steps/faz-13/02-compose-container.md) | tamam | (d6e69ea) |
| [03-giris-betigi-kurulumu](steps/faz-13/03-giris-betigi-kurulumu.md) | tamam | (c1e73b3) |
| [04-devices](steps/faz-13/04-devices.md) | tamam | (c503ef1) |
| [05-arm-yerel-faz13](steps/faz-13/05-arm-yerel-faz13.md) | tamam | (3ab97bf) |
| [06-faz13-kapisi](steps/faz-13/06-faz13-kapisi.md) | tamam | (3ba5502) |

## Devir notları

### faz-13/01-kapsam — tamam (10d45ef)
- Ne var: D-119 (kapı: devam, kapsam taslaktaki gibi); Faz 12 tablosu ve eski notlar docs/history/faz-12.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-13/02-compose-container.md; compose.rs `import_each`, import.rs `--container` yolu
- Karar: filo paneli, yayın, kart yine ertelendi (kullanıcı kararı)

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

### faz-13/04-devices — tamam (c503ef1)
- Ne var: manifest.rs `Serial.at`, `serial_at_ok`, `MAX_SERIAL_AT`; supervisor.rs `DevNode`, `private_dev_mounts` (open_tree + move_mount), düğüm grubu ek grup; sandbox.rs `DEV_NODE_RIGHTS`; compose.rs `device()`; import.rs `Options.serial`, `serial_line`
- Sonraki adımın kullanacağı: `[needs] serial = [{ path, at }]`; compose `devices: - /dev/ttyUSB0:/dev/ttyACM0`
- Çalıştır: `cargo test -p edgeslotd --test devices a_serial_port_at`
- Ölçüm: yok (pty sahte arka uç, x86). Kart: ölçülmedi
- Karar: D-122 (fd değil, özel /dev'e düğüm; i2c/gpio not; container yolunda ret)
- Açık/sorun: kök olmayan çalışma zamanında düğümün grubu eklentiye eklenmez (konak kullanıcısı dialout'ta olmalı); USB tak/çıkar kapsam dışı

### faz-13/05-arm-yerel-faz13 — tamam (3ab97bf)
- Ne var: scripts/serial_at_check.py (compose `devices` pty → import-compose → çalışma zamanı → master okur); arm-native.yml "Faz 13 checks" (podman API servisi, `--container --mirror`); compose.rs `/dev/pts/` seri sayılır
- Sonraki adımın kullanacağı: results/2026-12-07-serial-at{,-aarch64-native}.json, results/2026-12-07-compose-survey-container-aarch64-native.json
- Çalıştır: `sudo python3 scripts/serial_at_check.py --out results/<ad>.json`
- Ölçüm: serial-at x86 kapsayıcı ve aarch64 bulut VM geçti ("hello-serial" 0,01 s, x86); survey aarch64 VM: 6 servisten 4 aktarıldı, 3 çalışıyor (influxdb 8086, iki mosquitto). Kart: ölçülmedi
- Açık/sorun: VM'de grafana container-run `/run/podman/podman.sock: Permission denied` (x86'da çalışıyordu; soket dizini izni olabilir); node-red ve zigbee2mqtt Docker Hub 429 (mirror.gcr.io library dışını önbelleklemiyor)

### faz-13/06-faz13-kapisi — tamam (3ba5502)
- Ne var: scripts/gate_faz13.py (survey --container --mirror, serial, ready, profile, arm; podman API servisini kendisi başlatır); docs/steps/faz-14/01..06 taslak; rapor docs/reports/2026-12-07-faz-13-faz-sonu.md
- Sonraki adımın kullanacağı: results/2026-12-07-gate-faz13.json; faz-14 adım dosyaları
- Çalıştır: `sudo python3 scripts/gate_faz13.py --out results/<tarih>-gate-faz13.json`
- Ölçüm (x86 kapsayıcı): 5/5 geçti; survey 5 aktarıldı 5 çalışıyor (grafana, node-red podman; influxdb, iki mosquitto yerel); seri 0,01 s; after_timeout 60,02 s. ARM: VM sonuçları etiketli. Kart: ölçülmedi
- Açık/sorun: Faz 14 tablosu kapı kararından sonra 01-kapsam'da kurulur
