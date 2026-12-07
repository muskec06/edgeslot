# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-13/01-kapsam
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-07-faz-12-faz-sonu.md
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
| 13 | Compose podman yolu, giriş betiği kurulumu, devices, ARM ölçümü | 6 | taslak (kapı kararı bekleniyor) |

## Faz 13 (taslak; kapı kararı bekleniyor)

**Compose'ta podman yolu, giriş betiği kurulumu, `devices`, ARM ölçümü. Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-13/01-kapsam.md) | bekliyor |  |
| [02-compose-container](steps/faz-13/02-compose-container.md) | bekliyor |  |
| [03-giris-betigi-kurulumu](steps/faz-13/03-giris-betigi-kurulumu.md) | bekliyor |  |
| [04-devices](steps/faz-13/04-devices.md) | bekliyor |  |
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

### faz-12/06-faz12-kapisi — tamam (bu commit)
- Ne var: scripts/gate_faz12.py (ready, survey, compose, subuid, profile, arm [results/'tan]); faz raporu docs/reports/2026-12-07-faz-12-faz-sonu.md; docs/steps/faz-13/ taslağı; Faz 12 tablosu docs/history/faz-12.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-13/01-kapsam.md (kullanıcı kararıyla güncellenir)
- Çalıştır: `sudo python3 scripts/gate_faz12.py --out results/<ad>.json` (~6 dk; root + ağ)
- Ölçüm: 6/6 geçti (results/2026-12-07-gate-faz12.json). Kart: ölçülmedi
- Açık/sorun: kapı kararı kullanıcıda (devam / yön değiştir / dur)
