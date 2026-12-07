# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-12/06-faz12-kapisi
**Rapor sayacı:** 1/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-07-faz-12-ara-1.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM)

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
| 12 | Hazır işareti, AppArmor profili, gerçek compose, ARM ölçümü | 6 | aktif (D-115) |

## Faz 12

**Hazır işareti, AppArmor profili, gerçek compose dosyaları, ARM ölçümü (D-115). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-12/01-kapsam.md) | tamam | e7ba71f |
| [02-hazir-isareti](steps/faz-12/02-hazir-isareti.md) | tamam | (2afd528) |
| [03-apparmor-profili](steps/faz-12/03-apparmor-profili.md) | tamam | (4d64315) |
| [04-gercek-compose](steps/faz-12/04-gercek-compose.md) | tamam | (e9eff14) |
| [05-arm-yerel-faz11](steps/faz-12/05-arm-yerel-faz11.md) | tamam | (bu commit) |
| [06-faz12-kapisi](steps/faz-12/06-faz12-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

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

### faz-12/05-arm-yerel-faz11 — tamam (bu commit)
- Ne var: arm-native.yml'e "Faz 12 checks" adımı (after_timeout_check, compose_survey; continue-on-error, `--label`, artefakt)
- Sonraki adımın kullanacağı: results/2026-12-07-{after-timeout,compose-survey,subuid-apparmor,nginx-nonroot-apparmor}-aarch64-native.json
- Çalıştır: `gh api -X POST repos/muskec06/edgeslot/actions/workflows/arm-native.yml/dispatches -f ref=main`
- Ölçüm (aarch64 bulut VM, kart değil): after_timeout 60,09 s (`--ready-port none` 0,05 s); compose taraması 6 servis, 3 aktarıldı, 2 çalışıyor (x86 ile aynı); profilli subuid ve nginx --nonroot geçti; compose/influx geçti. Kart: ölçülmedi
- Açık/sorun: run dosyası 5. saniyede bir kez "0 s" gösterdi (5 s'lik yenileme sınırında okundu; ayrıntı 5 s'de bir yenilenir)
