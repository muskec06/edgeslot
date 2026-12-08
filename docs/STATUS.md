# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-17/02-compose-degisken
**Rapor sayacı:** 1/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-08-faz-16-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM), Faz 12 (2026-12-07, x86 + aarch64 bulut VM), Faz 13 (2026-12-07, x86 + aarch64 bulut VM), Faz 14 (2026-12-07, x86 + aarch64 bulut VM), Faz 15 (2026-12-08, x86 + aarch64 bulut VM), Faz 16 (2026-12-08, x86 + aarch64 bulut VM)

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
| 13 | Compose podman yolu, giriş betiği kurulumu, devices, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 14 | Container soket izni, bağlı dosyalar, imaj çekme sınırı, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 15 | Container yolunda aygıt, motor soketi grubu, önbellek budama, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 16 | Geçici klasörler, compose env_file/user, bellek sınırı, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 17 | Compose değişkenleri, secrets/configs, yerel sınır cgroup v2, ARM ölçümü | 6 | aktif (D-134) |

## Faz 17

**Compose değişkenleri (`.env`, `${VAR}`), `secrets`/`configs` dosyaları, yerel sınırın cgroup v2'de ölçümü, ARM ölçümü (D-134). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-17/01-kapsam.md) | tamam | (bu commit) |
| [02-compose-degisken](steps/faz-17/02-compose-degisken.md) | bekliyor |  |
| [03-compose-secrets-configs](steps/faz-17/03-compose-secrets-configs.md) | bekliyor |  |
| [04-yerel-sinir-vm](steps/faz-17/04-yerel-sinir-vm.md) | bekliyor |  |
| [05-arm-yerel-faz17](steps/faz-17/05-arm-yerel-faz17.md) | bekliyor |  |
| [06-faz17-kapisi](steps/faz-17/06-faz17-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-16/05-arm-yerel-faz16 — tamam (173649a)
- Ne var: scripts/compose_limits_check.py (node-red, compose `env_file` + `environment` + `user` + `mem_limit 256m` + `cpus 0.5`, container yolu; podman inspect + cgroup v2/v1 sınırı); arm-native.yml "Faz 16 checks"
- Sonraki adımın kullanacağı: results/2026-12-08-compose-limits{,-aarch64-native}.json
- Çalıştır: `sudo python3 scripts/compose_limits_check.py --out results/<ad>.json` (podman API soketi)
- Ölçüm: x86 kapsayıcı: 1880 4,1 s, bellek 38,8 MB / 256 MB, cgroup v1 sınırı 268435456; aarch64 bulut VM: 1880 2,0 s, 38,8 MB / 256 MB, cgroup v2 memory.max 268435456, User 1000:1000, env_file değişkeni var, `environment` üstün. Kart: ölçülmedi
- Açık/sorun: yerel yolda `[limits]`'in kartta uygulanması ölçülmedi (Faz 1'den beri cgroup testi x86'da)

### faz-16/06-faz16-kapisi — tamam (0c1b78e)
- Ne var: scripts/gate_faz16.py (limits, device, serial, units, tmp, profile, arm) 7/7; results/2026-12-08-gate-faz16.json; docs/steps/faz-17/01..06 taslağı; faz raporu
- Sonraki adımın kullanacağı: kapı kararı "Devam (taslak)" (2026-12-08) → faz-17/01 DECISIONS'a D-134 olarak yazar
- Çalıştır: `sudo python3 scripts/gate_faz16.py --out results/<tarih>-gate-faz16.json` (podman)
- Ölçüm (x86 kapsayıcı): node-red compose sınırlı 1880 17,7 s (çekme dahil), 39,5 MB / 256 MB, cgroup sınırı 268435456; tmp: bir test ikilisi 12 klasörü koşu klasörüne bıraktı, dışarıda yeni yok. Kart: ölçülmedi

### faz-17/01-kapsam — tamam (bu commit)
- Ne var: D-134 (kapı: devam, kapsam taslaktaki gibi); Faz 16 tablosu ve notları docs/history/faz-16.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-17/02-compose-degisken.md; compose.rs `read`, `env_files`
- Karar: filo paneli, yayın, kart yine ertelendi (kullanıcı kararı)
