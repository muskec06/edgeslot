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
