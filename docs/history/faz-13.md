# Faz 13 — eski devir notları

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
