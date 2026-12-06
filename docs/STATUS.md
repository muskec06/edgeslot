# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-10/01-kapsam (kapı kararı bekleniyor)
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-06-faz-9-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM)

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
| 10 | Başlatma sırası, compose, ayrı kullanıcı, veri bağlama | 6 | taslak (kapı kararı bekleniyor) |

## Faz 10

**Başlatma sırası, compose içe aktarma, kök olmayan ayrı kullanıcı, veri bağlama (taslak; kapı kararı bekleniyor). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-10/01-kapsam.md) | bekliyor |  |
| [02-baslatma-sirasi](steps/faz-10/02-baslatma-sirasi.md) | bekliyor |  |
| [03-compose-ice-aktarma](steps/faz-10/03-compose-ice-aktarma.md) | bekliyor |  |
| [04-kok-olmayan-kullanici](steps/faz-10/04-kok-olmayan-kullanici.md) | bekliyor |  |
| [05-veri-baglama](steps/faz-10/05-veri-baglama.md) | bekliyor |  |
| [06-faz10-kapisi](steps/faz-10/06-faz10-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-9/04-arm-yerel-olcum — tamam (3ed6cce)
- Ne var: arm-native.yml'e bench (--quick), import_compare (`--label`), nginx_log_check `--nonroot` (`--label`, arch makineden); ara rapor docs/reports/2026-12-06-faz-9-ara-1.md
- Çalıştır: GitHub Actions → arm-native → Run workflow (depo public iken); artefakt `arm-native`
- Ölçüm (bulut VM aarch64, kart değil): boşta 2,5 MB, açılış 4,7 ms, p99 12,9 µs; 5 servis porta 11–42 ms (Docker 77–111 ms), servis belleği eşit, disk %13–50 az (results/2026-12-06-*-aarch64-native.json)
- Açık/sorun: koşucuda `apparmor_restrict_unprivileged_userns=1` → kök olmayan bağlama yok, eklenti reddediliyor (tasarlandığı gibi); bench `edgeslotd_bytes_x86_64` alanı yerel ikiliyi gösteriyor (label_note)

### faz-9/05-config-yardimi — tamam (684ec29)
- Ne var: import.rs `Options.config`, `config_flag`, `config_ext`, `mount_target_ok` (--mounts: config'te geçen yollar kendi yerine bağlı); main.rs `--config <dosya>[:<yol>]`; trial.rs öneriler `--config <file>` diye; scripts/configs/{telegraf,fluent-bit}.conf; import_try.py `CONFIGS`
- Sonraki adımın kullanacağı: `scripts/import_try.py --out ..` (7 imaj), `scripts/nginx_log_check.py [--nonroot]` kapı için
- Çalıştır: `python3 scripts/import_try.py --only telegraf,fluent-bit --out results/<ad>.json` (root + ağ)
- Ölçüm (x86 konteyner): --try önerileriyle 6/7 düzeliyor (önce 4/7; telegraf, fluent-bit config ile); nginx --mounts 200 (kök ve nobody). results/2026-12-06-import-try-config.json, *-nginx-*.json. Kart: ölçülmedi
- Karar: D-105
- Açık/sorun: edgex-core-data yine yalnız tavsiye (secret store başka servis)

### faz-9/06-faz9-kapisi — tamam (bu commit)
- Ne var: scripts/gate_faz9.py (links, nonroot, try, arm [results/'tan], pgmounts, pull); faz raporu docs/reports/2026-12-06-faz-9-faz-sonu.md; docs/steps/faz-10/ taslağı
- Sonraki adımın kullanacağı: docs/steps/faz-10/01-kapsam.md (kullanıcı kararıyla güncellenir)
- Çalıştır: `python3 scripts/gate_faz9.py --out results/<ad>.json` (~10 dk; root + docker)
- Ölçüm: 6/6 geçti (results/2026-12-06-gate-faz9.json); --try 6/7, nginx 200 + günlük (kök/nobody). Kart: ölçülmedi
- Açık/sorun: kapı kararı bekleniyor (devam / yön değiştir / dur)
