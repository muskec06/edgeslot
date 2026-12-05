# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-8/03-import-deneme
**Rapor sayacı:** 1/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-05-faz-7-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2)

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
| 8 | İmaj görünümü, import denemesi, pull farkı, ARM öykünmesi | 6 | aktif (D-097) |

## Faz 8

**İmaj görünümü, import denemesi, pull farkı, ARM öykünmesi. Ana platform x86_64 (D-066). Kart yok (D-049).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-8/01-kapsam.md) | tamam | 2441835 |
| [02-imaj-gorunumu](steps/faz-8/02-imaj-gorunumu.md) | tamam | (bu commit) |
| [03-import-deneme](steps/faz-8/03-import-deneme.md) | bekliyor |  |
| [04-pull-fark](steps/faz-8/04-pull-fark.md) | bekliyor |  |
| [05-arm-oykunme](steps/faz-8/05-arm-oykunme.md) | bekliyor |  |
| [06-faz8-kapisi](steps/faz-8/06-faz8-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-7/06-faz7-kapisi — tamam (ddf4bec)
- Ne var: scripts/gate_faz7.py (import_batch, delta --oci --split, postgres_check, fleet_sim --oci 5 cihaz, agent_memory); faz raporu; docs/steps/faz-8/ taslağı
- Sonraki adımın kullanacağı: docs/steps/faz-8/01-kapsam.md (kullanıcı kararıyla güncellenir)
- Çalıştır: `python3 scripts/gate_faz7.py --out results/<ad>.json` (~12 dk; root + docker)
- Ölçüm: 5/5 geçti (results/2026-12-05-gate-faz7.json); 11/20 imaj, postgres 1,2 s. Kart: ölçülmedi
- Açık/sorun: yok (kapı kararı: Devam, D-097)

### faz-8/01-kapsam — tamam (2441835)
- Ne var: D-097 (kapı: devam, kapsam taslaktaki gibi); Faz 7 tablosu ve eski notlar docs/history/faz-7.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-8/02-imaj-gorunumu.md; supervisor.rs `private_dev`
- Karar: filo paneli ve yayın yine ertelendi (kullanıcı kararı)

### faz-8/02-imaj-gorunumu — tamam (bu commit)
- Ne var: manifest `Mount` (`[[mount]]`: source/work/tmpfs), crates/edgeslotd/src/mounts.rs (`Plan::build/apply/rules`: gölge tmpfs + geri bağlama, kaynak ağaçları çalışma zamanında `open_tree`), supervisor `new_mount_ns`, `open_work_dir`, `mount_plan`; sandbox `mount_rules`, `Rules::access_at`; import `--mounts` (`image_mounts`)
- Sonraki adımın kullanacağı: `import_batch.py --import-arg=--mounts`, `postgres_check.py --mounts`
- Çalıştır: `python3 scripts/import_batch.py --import-arg=--mounts --out results/<ad>.json` (root + docker)
- Ölçüm (x86): --mounts ile 13/20 (nginx, vector eklendi; results/2026-12-05-import-batch-mounts.json); postgres soket ayarsız 1,2 s, sorgu 42 (results/2026-12-05-postgres-mounts.json). Kart: ölçülmedi
- Karar: D-098 (import varsayılanı yol yeniden yazma kalır; bağlama kök ister)
- Açık/sorun: nginx günlükleri iş klasöründe dosyaya gider (imajdaki /dev/stdout bağları paketlenmiyor)
