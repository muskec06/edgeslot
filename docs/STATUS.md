# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-11/05-arm-yerel-faz10
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-06-faz-11-ara-1.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86)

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
| 11 | Compose adları, kök olmayan /dev, giriş betiği env, ARM ölçümü | 6 | aktif (D-111) |

## Faz 11

**Compose servis adları, kök olmayan /dev, giriş betiği env, ARM ölçümü (D-111). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-11/01-kapsam.md) | tamam | 3af18c9 |
| [02-compose-ad-cozme](steps/faz-11/02-compose-ad-cozme.md) | tamam | 38d3a9c |
| [03-kok-olmayan-dev](steps/faz-11/03-kok-olmayan-dev.md) | tamam | a881bed |
| [04-giris-betigi-env](steps/faz-11/04-giris-betigi-env.md) | tamam | (bu commit) |
| [05-arm-yerel-faz10](steps/faz-11/05-arm-yerel-faz10.md) | bekliyor |  |
| [06-faz11-kapisi](steps/faz-11/06-faz11-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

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

### faz-11/04-giris-betigi-env — tamam (bu commit)
- Ne var: import.rs `script_defaults`, `entry_script_env`, `Imported.script_env` (+ not); trial.rs `Context.script_env`/`volumes`, `volumes_of`, başarısız koşuda `--env` önerisi; import_try `--env` uygular, influxdb ADVICE kaldırıldı
- Sonraki adımın kullanacağı: —
- Çalıştır: `sudo python3 scripts/import_try.py --out results/<ad>.json` (root + ağ, ~10 dk)
- Ölçüm (x86 konteyner): `--try` önerisiyle 6/7, elle tavsiye 0; influxdb yalnız önerilen `--env`lerle (results/2026-12-06-import-try-script-env.json). Kart: ölçülmedi
- Karar: D-114
- Açık/sorun: 05'in yan etkisi (`--mounts`'lu postgres'te `--init` önerisi yoktu) düzeltildi; ara rapor docs/reports/2026-12-06-faz-11-ara-1.md
