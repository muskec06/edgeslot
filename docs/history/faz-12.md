# Faz 12 — tablo ve eski devir notları

## Faz 12

**Hazır işareti, AppArmor profili, gerçek compose dosyaları, ARM ölçümü (D-115). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](../steps/faz-12/01-kapsam.md) | tamam | e7ba71f |
| [02-hazir-isareti](../steps/faz-12/02-hazir-isareti.md) | tamam | 2afd528 |
| [03-apparmor-profili](../steps/faz-12/03-apparmor-profili.md) | tamam | 4d64315 |
| [04-gercek-compose](../steps/faz-12/04-gercek-compose.md) | tamam | e9eff14 |
| [05-arm-yerel-faz11](../steps/faz-12/05-arm-yerel-faz11.md) | tamam | 0466c58 |
| [06-faz12-kapisi](../steps/faz-12/06-faz12-kapisi.md) | tamam | 52fb0e5 |

### faz-12/01-kapsam — tamam (e7ba71f)
- Ne var: D-115 (kapı: devam, kapsam taslaktaki gibi); Faz 11 tablosu ve eski notlar docs/history/faz-11.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-12/02-hazir-isareti.md; supervisor.rs `deps_ready`/`slot_ready`, import.rs `ready_port`
- Karar: filo paneli, yayın, kart yine ertelendi (kullanıcı kararı)

### faz-12/02-hazir-isareti — tamam (2afd528)
- Ne var: manifest `after_timeout` (varsayılan 60 s, 0 = sonsuz); supervisor.rs `Slot.waiting_since`, `after_timeout()`, süre dolunca uyarı + başlat; run dosyası "waiting for X (N s of T s)" (5 s'de bir); import `--ready-port <port>|none`; compose ready_port yalnız healthcheck/yayımlanan port; `--try` port açılmazsa `--ready-port` önerir
- Sonraki adımın kullanacağı: `Manifest.after_timeout`, `AFTER_TIMEOUT_DEFAULT`
- Çalıştır: `sudo python3 scripts/after_timeout_check.py --out results/<ad>.json` (~70 s; root + ağ)
- Ölçüm (x86 konteyner): ready_port 8094 açılmayan telegraf'a bağlı mosquitto 60,06 s'de başladı (uyarıyla); `--ready-port none` ile 0,05 s. Kart: ölçülmedi
- Karar: D-116

### faz-12/03-apparmor-profili — tamam (4d64315)
- Ne var: packaging/apparmor/edgeslotd (yalnız `userns`); release.sh `apparmor-edgeslotd`; install.sh kurar/yükler/kaldırır (test_install_sh denetler); scripts/apparmor_load.sh (derleme klasörü ikilisi için `edgeslotd-local`); subuid_check/nginx_log_check `--apparmor`; arm-native adımı
- Sonraki adımın kullanacağı: `--apparmor` bayrağı (ikili kopyasına yükler); profil yolu /var/lib/edgeslot/runtime/edgeslotd/*/edgeslotd
- Çalıştır: `gh api -X POST repos/muskec06/edgeslot/actions/workflows/arm-native.yml/dispatches -f ref=main`
- Ölçüm (aarch64 bulut VM, apparmor_restrict_unprivileged_userns=1): profilsiz subuid düşüyor (uid 1002, /dev görünür); profille subuid_check geçti (uid 231072–74, /dev gizli, [[mount]] yazılabilir), nginx --nonroot 200/404. Kart: ölçülmedi
- Karar: D-117
- Açık/sorun: profil ikili yoluna bağlı; ilk CI koşusu betikler ikiliyi kopyaladığı için etkisizdi (düzeltildi)

### faz-12/04-gercek-compose — tamam (e9eff14)
- Ne var: scripts/compose/survey/{nodered,grafana-influx,zigbee}; scripts/compose_survey.py; compose.rs `import_each` (servis başına sonuç), tek dosyalı bağlı klasör → config; import.rs `is_interpreter` (`node index.js` yorumlanan, D-080)
- Sonraki adımın kullanacağı: `compose::import_each`; results/2026-12-07-compose-survey.json
- Çalıştır: `sudo python3 scripts/compose_survey.py --out results/<ad>.json` (~5 dk; root + ağ)
- Ölçüm (x86 konteyner): 6 servis; 3 aktarıldı, 2 çalışıyor (iki mosquitto); düşme: yorumlanan imaj 3 (node-red, zigbee2mqtt, grafana), influxdb 2.7 giriş betiği kurulumu 1. Kart: ölçülmedi
- Karar: D-118; ara rapor docs/reports/2026-12-07-faz-12-ara-1.md
- Açık/sorun: yorumlanan imajlar için compose'ta podman yolu, giriş betiği varsayılanları ve `devices` eşleme → Faz 13 adayı

### faz-12/05-arm-yerel-faz11 — tamam (0466c58)
- Ne var: arm-native.yml'e "Faz 12 checks" adımı (after_timeout_check, compose_survey; continue-on-error, `--label`, artefakt)
- Sonraki adımın kullanacağı: results/2026-12-07-{after-timeout,compose-survey,subuid-apparmor,nginx-nonroot-apparmor}-aarch64-native.json
- Çalıştır: `gh api -X POST repos/muskec06/edgeslot/actions/workflows/arm-native.yml/dispatches -f ref=main`
- Ölçüm (aarch64 bulut VM, kart değil): after_timeout 60,09 s (`--ready-port none` 0,05 s); compose taraması 6 servis, 3 aktarıldı, 2 çalışıyor (x86 ile aynı); profilli subuid ve nginx --nonroot geçti; compose/influx geçti. Kart: ölçülmedi
- Açık/sorun: run dosyası 5. saniyede bir kez "0 s" gösterdi (5 s'lik yenileme sınırında okundu; ayrıntı 5 s'de bir yenilenir)

### faz-12/06-faz12-kapisi — tamam (52fb0e5)
- Ne var: scripts/gate_faz12.py (ready, survey, compose, subuid, profile, arm [results/'tan]); faz raporu docs/reports/2026-12-07-faz-12-faz-sonu.md; docs/steps/faz-13/ taslağı; Faz 12 tablosu docs/history/faz-12.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-13/01-kapsam.md (kullanıcı kararıyla güncellenir)
- Çalıştır: `sudo python3 scripts/gate_faz12.py --out results/<ad>.json` (~6 dk; root + ağ)
- Ölçüm: 6/6 geçti (results/2026-12-07-gate-faz12.json). Kart: ölçülmedi
- Açık/sorun: kapı kararı: Devam (D-119)
