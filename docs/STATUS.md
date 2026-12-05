# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-8/05-arm-oykunme
**Rapor sayacı:** 3/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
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
| [02-imaj-gorunumu](steps/faz-8/02-imaj-gorunumu.md) | tamam | 41218c1 |
| [03-import-deneme](steps/faz-8/03-import-deneme.md) | tamam | 7a9fd5c |
| [04-pull-fark](steps/faz-8/04-pull-fark.md) | tamam | (bu commit) |
| [05-arm-oykunme](steps/faz-8/05-arm-oykunme.md) | bekliyor |  |
| [06-faz8-kapisi](steps/faz-8/06-faz8-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-8/02-imaj-gorunumu — tamam (41218c1)
- Ne var: manifest `Mount` (`[[mount]]`: source/work/tmpfs), crates/edgeslotd/src/mounts.rs (`Plan::build/apply/rules`: gölge tmpfs + geri bağlama, kaynak ağaçları çalışma zamanında `open_tree`), supervisor `new_mount_ns`, `open_work_dir`, `mount_plan`; sandbox `mount_rules`, `Rules::access_at`; import `--mounts` (`image_mounts`)
- Sonraki adımın kullanacağı: `import_batch.py --import-arg=--mounts`, `postgres_check.py --mounts`
- Çalıştır: `python3 scripts/import_batch.py --import-arg=--mounts --out results/<ad>.json` (root + docker)
- Ölçüm (x86): --mounts ile 13/20 (nginx, vector eklendi; results/2026-12-05-import-batch-mounts.json); postgres soket ayarsız 1,2 s, sorgu 42 (results/2026-12-05-postgres-mounts.json). Kart: ölçülmedi
- Karar: D-098 (import varsayılanı yol yeniden yazma kalır; bağlama kök ister)
- Açık/sorun: nginx günlükleri iş klasöründe dosyaya gider (imajdaki /dev/stdout bağları paketlenmiyor)

### faz-8/03-import-deneme — tamam (7a9fd5c)
- Ne var: crates/edgeslot-tool/src/trial.rs (`run`: geçici kök + süreç içi Supervisor, `suggest`, `Context`), import `--try <s>`, `Imported::init_candidates`; scripts/import_try.py (öneriyi uygula → yeniden dene)
- Sonraki adımın kullanacağı: `trial::run(pkg, &Signer, secs, port)`; `python3 scripts/import_try.py`
- Çalıştır: `edgeslot import <imaj> --arch x86_64 --mounts --try 10` (root)
- Ölçüm (x86): kalan 7 imajın 7'sine öneri; 4'ü uygulanınca çalıştı (promtail --net open, node-exporter --read /sys, postgres --init initdb, influxdb veri yolu tavsiyesi elle) (results/2026-12-05-import-try.json). Kart: ölçülmedi
- Karar: D-099 (öneriler kendiliğinden uygulanmaz)
- Açık/sorun: telegraf/fluent-bit/edgex yalnız tavsiye (config/bağımlı servis); import_batch hâlâ seçeneksiz koşar

### faz-8/04-pull-fark — tamam (bu commit)
- Ne var: fetch.rs `fetch_via` (klasör ya da `Remote`), `fetch_oci`; oci.rs `Client::pull` artık bu yolu kullanır (fark + `.part` devamı); CLI çıktısı `(delta)`/`(resumed)`; scripts/delta_measure.py `--pull`
- Sonraki adımın kullanacağı: `fetch::fetch_oci(Client, &Entry, cache, trust)`
- Çalıştır: `python3 scripts/delta_measure.py --split --pull --out results/<ad>.json` (docker)
- Ölçüm (x86, registry:2, bayt makineden bağımsız): pull = depo indirmesi ±1,2 KB; config-only %98,9, fluent-bit %39,9 tasarruf (results/2026-12-05-delta-pull.json)
- Açık/sorun: yok
