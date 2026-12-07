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

### faz-11/03-kok-olmayan-dev — tamam (a881bed)
- Ne var: supervisor.rs `userns_dev_ok`; kök olmayan yolda `dev_hidden` + her çocukta `UserNs::Own` (subuid yoksa); `features.private_dev`; tests/sandbox.rs `dev_is_private_in_a_runtime_that_is_not_root`; subuid_check `/dev` sınaması; scripts/userns_spawn_cost.py
- Sonraki adımın kullanacağı: —
- Çalıştır: `sudo python3 scripts/subuid_check.py --out results/<ad>.json`
- Ölçüm (x86 konteyner, nobody): başlatma başına +385–559 µs medyan (results/2026-12-06-nonroot-dev-cost.json); subuid'li eklenti /dev/ptmx'i görmüyor, /dev/null aygıt (results/2026-12-06-subuid-private-dev.json). Kart: ölçülmedi
- Karar: D-113
- Açık/sorun: —

## Faz 11 tablosu

**Compose servis adları, kök olmayan /dev, giriş betiği env, ARM ölçümü (D-111). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-11/01-kapsam.md) | tamam | 3af18c9 |
| [02-compose-ad-cozme](steps/faz-11/02-compose-ad-cozme.md) | tamam | 38d3a9c |
| [03-kok-olmayan-dev](steps/faz-11/03-kok-olmayan-dev.md) | tamam | a881bed |
| [04-giris-betigi-env](steps/faz-11/04-giris-betigi-env.md) | tamam | 8d4313a |
| [05-arm-yerel-faz10](steps/faz-11/05-arm-yerel-faz10.md) | tamam | deebd46 |
| [06-faz11-kapisi](steps/faz-11/06-faz11-kapisi.md) | tamam | 61b4b04 |

### faz-11/04-giris-betigi-env — tamam (8d4313a)
- Ne var: import.rs `script_defaults`, `entry_script_env`, `Imported.script_env` (+ not); trial.rs `Context.script_env`/`volumes`, `volumes_of`, başarısız koşuda `--env` önerisi; import_try `--env` uygular, influxdb ADVICE kaldırıldı
- Sonraki adımın kullanacağı: —
- Çalıştır: `sudo python3 scripts/import_try.py --out results/<ad>.json` (root + ağ, ~10 dk)
- Ölçüm (x86 konteyner): `--try` önerisiyle 6/7, elle tavsiye 0; influxdb yalnız önerilen `--env`lerle (results/2026-12-06-import-try-script-env.json). Kart: ölçülmedi
- Karar: D-114
- Açık/sorun: 05'in yan etkisi (`--mounts`'lu postgres'te `--init` önerisi yoktu) düzeltildi; ara rapor docs/reports/2026-12-06-faz-11-ara-1.md

### faz-11/05-arm-yerel-faz10 — tamam (deebd46)
- Ne var: arm-native.yml'e compose/subuid/influx adımı (continue-on-error, artefakt); üç betiğe `--label`; edge-stack influxdb 1.11-alpine (çok mimarili)
- Sonraki adımın kullanacağı: results/2026-12-06-{compose,subuid,influx}-aarch64-native.json (kapı bunları results/'tan okur)
- Çalıştır: `gh api -X POST repos/muskec06/edgeslot/actions/workflows/arm-native.yml/dispatches -f ref=main` (depo public olmalı)
- Ölçüm (aarch64 bulut VM, kart değil): compose 3/3 çalışıyor, MQTT→influx 21.5; influx 2.7 --mounts veri yeniden başlatmada duruyor; subuid: AppArmor kısıtında (apparmor_restrict_unprivileged_userns=1) eski davranışa düşüyor, iki uyarı, /dev görünür, [[mount]]lı eklenti başlamıyor. Kart: ölçülmedi
- Karar: —
- Açık/sorun: Ubuntu 24.04 varsayılanında subuid/özel /dev kök olmayan yolda çalışmaz (AppArmor profili gerekir; belgede); deebd46 check FAIL iken push edildi (betik hatası: `| tail` çıkış kodu): neden tests/rollback.rs `bad_versions_roll_back_good_one_stays` zamanlama kararsızlığı (yük altında 37 s), aynı ağaçta yeniden check OK

### faz-11/06-faz11-kapisi — tamam (61b4b04)
- Ne var: scripts/gate_faz11.py (compose, subuid, try, arm [results/'tan], influx, pgmounts, nonroot); faz raporu docs/reports/2026-12-06-faz-11-faz-sonu.md; docs/steps/faz-12/ taslağı; Faz 11 tablosu docs/history/faz-11.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-12/01-kapsam.md (kullanıcı kararıyla güncellenir)
- Çalıştır: `sudo python3 scripts/gate_faz11.py --out results/<ad>.json` (~7 dk; root + docker + ağ)
- Ölçüm: 7/7 geçti (results/2026-12-06-gate-faz11.json). Kart: ölçülmedi
- Açık/sorun: kapı kararı: Devam (D-115); dockerd konteynerde boşta kapanıyor, kapıdan önce başlatılmalı
