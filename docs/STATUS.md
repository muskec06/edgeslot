# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-16/01-kapsam
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-08-faz-15-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM), Faz 12 (2026-12-07, x86 + aarch64 bulut VM), Faz 13 (2026-12-07, x86 + aarch64 bulut VM), Faz 14 (2026-12-07, x86 + aarch64 bulut VM), Faz 15 (2026-12-08, x86 + aarch64 bulut VM)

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
| 16 | Geçici klasörler, compose env_file/user, bellek sınırı, ARM ölçümü | 6 | aktif (kapı: devam) |

## Faz 16

**Geçici klasör temizliği, compose `env_file`/`user`, compose bellek sınırı, ARM ölçümü (kapı kararı: devam, 2026-12-08). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-16/01-kapsam.md) | bekliyor |  |
| [02-gecici-klasor](steps/faz-16/02-gecici-klasor.md) | bekliyor |  |
| [03-compose-env-file](steps/faz-16/03-compose-env-file.md) | bekliyor |  |
| [04-compose-kaynak-siniri](steps/faz-16/04-compose-kaynak-siniri.md) | bekliyor |  |
| [05-arm-yerel-faz16](steps/faz-16/05-arm-yerel-faz16.md) | bekliyor |  |
| [06-faz16-kapisi](steps/faz-16/06-faz16-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-15/04-onbellek-budama — tamam (ba09b5d)
- Ne var: import.rs `prune_cache(dir, max_bytes, older_than)` (mtime'a göre en eski önce), `cache_hit` mtime yeniler, `auto_prune` (`EDGESLOT_BLOB_CACHE_MAX_MB`); main.rs `cache prune` + `age()`; tests/oci.rs budama bölümü
- Sonraki adımın kullanacağı: `edgeslot cache prune --dir <önbellek> --max-mb N`
- Çalıştır: `cargo test -p edgeslot-tool --test oci image_pulls`
- Ölçüm: yok (işlevsel test; x86)
- Karar: D-130
- Ara rapor: docs/reports/2026-12-07-faz-15-ara-1.md

### faz-15/05-arm-yerel-faz15 — tamam (dda0fe2)
- Ne var: arm-native.yml "Faz 15 checks" (container_device_check, engine_group_check, cache prune); scripts/engine_group_check.py (gerçek systemd'de install.sh drop-in'i, soketi bağlayarak ping); devices.rs testi son satırı bekliyor (yarış giderildi)
- Sonraki adımın kullanacağı: results/2026-12-08-{container-device,engine-group}-aarch64-native.json, cache-prune-aarch64-native.txt
- Çalıştır: `sudo python3 scripts/engine_group_check.py --out results/<ad>.json` (systemd + podman.socket)
- Ölçüm (aarch64 bulut VM): container'da /dev/ttyACM0 88:0, node-red 1880 1,0 s; podman.socket root:edgeslot-engine 0660, /run/podman 0700; grup üyesi bağdan 200, grupsuz reddedildi; budama 3 MB'lık eski girdiyi sildi. Kart: ölçülmedi
- Açık/sorun: oturum diski testlerin /tmp'de bıraktığı ~23 bin klasörle doldu (elle temizlendi); testlerin geçici klasör temizliği ayrı ele alınmalı

### faz-15/06-faz15-kapisi — tamam (bu commit)
- Ne var: scripts/gate_faz15.py (device, binds, serial, units, install, profile, arm) 7/7; results/2026-12-08-gate-faz15.json; docs/steps/faz-16/01..06 taslağı; faz raporu
- Sonraki adımın kullanacağı: kapı kararı "Devam (taslak)" (2026-12-08) → faz-16/01 DECISIONS'a D-131 olarak yazar
- Çalıştır: `sudo python3 scripts/gate_faz15.py --out results/<tarih>-gate-faz15.json` (podman)
- Ölçüm (x86 kapsayıcı): container'da /dev/ttyACM0 88:0, node-red 1880 15,0 s (imaj çekme dahil); binds 3,1/3,0 s. ARM: VM sonuçları. Kart: ölçülmedi
