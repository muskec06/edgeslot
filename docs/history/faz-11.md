# Faz 11 — eski devir notları

### faz-11/01-kapsam — tamam (3af18c9)
- Ne var: D-111 (kapı: devam, kapsam taslaktaki gibi); Faz 10 tablosu ve eski notlar docs/history/faz-10.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-11/02-compose-ad-cozme.md; compose.rs `services`/`import_all`, import.rs `[[mount]]` yazımı
- Karar: filo paneli, yayın, kart yine ertelendi (kullanıcı kararı)

### faz-11/02-compose-ad-cozme — tamam (38d3a9c)
- Ne var: compose.rs `Service.aliases`, `ready_port`, `health_port`; import.rs `Options.hosts` (→ paket `files/etc/hosts` + `[[mount]]`), `Options.ready_port`; edge-stack telegraf.conf servis adlarıyla; compose_check `--mounts` + `wiring`
- Sonraki adımın kullanacağı: —
- Çalıştır: `sudo python3 scripts/compose_check.py --out results/<ad>.json` (root + ağ)
- Ölçüm (x86 konteyner): servis adlı edge-stack 3/3 çalışıyor, 0 yeniden başlatma, MQTT→influx 21.5, influx healthcheck → ready_port 8086 (results/2026-12-06-compose-service-names.json). Kart: ölçülmedi
- Karar: D-112
- Açık/sorun: healthcheck'siz serviste ready_port imajın ilk TCP portu (telegraf 8094 açılmayabilir)
