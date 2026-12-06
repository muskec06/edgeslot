# Faz 8 — eski devir notları

### faz-8/01-kapsam — tamam (2441835)
- Ne var: D-097 (kapı: devam, kapsam taslaktaki gibi); Faz 7 tablosu ve eski notlar docs/history/faz-7.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-8/02-imaj-gorunumu.md; supervisor.rs `private_dev`
- Karar: filo paneli ve yayın yine ertelendi (kullanıcı kararı)

### faz-8/02-imaj-gorunumu — tamam (41218c1)
- Ne var: manifest `Mount` (`[[mount]]`: source/work/tmpfs), crates/edgeslotd/src/mounts.rs (`Plan::build/apply/rules`: gölge tmpfs + geri bağlama, kaynak ağaçları çalışma zamanında `open_tree`), supervisor `new_mount_ns`, `open_work_dir`, `mount_plan`; sandbox `mount_rules`, `Rules::access_at`; import `--mounts` (`image_mounts`)
- Sonraki adımın kullanacağı: `import_batch.py --import-arg=--mounts`, `postgres_check.py --mounts`
- Çalıştır: `python3 scripts/import_batch.py --import-arg=--mounts --out results/<ad>.json` (root + docker)
- Ölçüm (x86): --mounts ile 13/20 (nginx, vector eklendi; results/2026-12-05-import-batch-mounts.json); postgres soket ayarsız 1,2 s, sorgu 42 (results/2026-12-05-postgres-mounts.json). Kart: ölçülmedi
- Karar: D-098 (import varsayılanı yol yeniden yazma kalır; bağlama kök ister)
- Açık/sorun: nginx günlükleri iş klasöründe dosyaya gider (imajdaki /dev/stdout bağları paketlenmiyor)

## Faz 8

**İmaj görünümü, import denemesi, pull farkı, ARM öykünmesi. Ana platform x86_64 (D-066). Kart yok (D-049).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-8/01-kapsam.md) | tamam | 2441835 |
| [02-imaj-gorunumu](steps/faz-8/02-imaj-gorunumu.md) | tamam | 41218c1 |
| [03-import-deneme](steps/faz-8/03-import-deneme.md) | tamam | 7a9fd5c |
| [04-pull-fark](steps/faz-8/04-pull-fark.md) | tamam | 28e1676 |
| [05-arm-oykunme](steps/faz-8/05-arm-oykunme.md) | tamam | 2b2d51f |
| [06-faz8-kapisi](steps/faz-8/06-faz8-kapisi.md) | tamam | (kapı commit'i) |

### faz-8/03-import-deneme — tamam (7a9fd5c)
- Ne var: crates/edgeslot-tool/src/trial.rs (`run`: geçici kök + süreç içi Supervisor, `suggest`, `Context`), import `--try <s>`, `Imported::init_candidates`; scripts/import_try.py (öneriyi uygula → yeniden dene)
- Sonraki adımın kullanacağı: `trial::run(pkg, &Signer, secs, port)`; `python3 scripts/import_try.py`
- Çalıştır: `edgeslot import <imaj> --arch x86_64 --mounts --try 10` (root)
- Ölçüm (x86): kalan 7 imajın 7'sine öneri; 4'ü uygulanınca çalıştı (promtail --net open, node-exporter --read /sys, postgres --init initdb, influxdb veri yolu tavsiyesi elle) (results/2026-12-05-import-try.json). Kart: ölçülmedi
- Karar: D-099 (öneriler kendiliğinden uygulanmaz)
- Açık/sorun: telegraf/fluent-bit/edgex yalnız tavsiye (config/bağımlı servis); import_batch hâlâ seçeneksiz koşar

### faz-8/04-pull-fark — tamam (28e1676)
- Ne var: fetch.rs `fetch_via` (klasör ya da `Remote`), `fetch_oci`; oci.rs `Client::pull` artık bu yolu kullanır (fark + `.part` devamı); CLI çıktısı `(delta)`/`(resumed)`; scripts/delta_measure.py `--pull`
- Sonraki adımın kullanacağı: `fetch::fetch_oci(Client, &Entry, cache, trust)`
- Çalıştır: `python3 scripts/delta_measure.py --split --pull --out results/<ad>.json` (docker)
- Ölçüm (x86, registry:2, bayt makineden bağımsız): pull = depo indirmesi ±1,2 KB; config-only %98,9, fluent-bit %39,9 tasarruf (results/2026-12-05-delta-pull.json)
- Açık/sorun: yok

### faz-8/05-arm-oykunme — tamam (bu commit)
- Ne var: import_batch.py `--arch armv7|aarch64` (`binfmt()`, `TRIPLES`, ARM edgeslotd qemu-user altında), postgres_check.py `--arch`; .github/workflows/arm-native.yml (elle, ubuntu-24.04-arm); ara rapor docs/reports/2026-12-05-faz-8-ara-1.md
- Çalıştır: `python3 scripts/import_batch.py --arch armv7 --import-arg=--mounts --out results/<ad>.json` (root)
- Ölçüm (öykünme, kart değil): armv7 15/20 (3'ünün armv7 imajı yok), postgres `--init` ile sorgu 42; aarch64 nats/mosquitto/nginx çalışıyor, redis qemu altında ARM64-COW denetimine takılıyor (results/2026-12-05-*-emu.json)
- Karar: D-100
- Açık/sorun: qemu-user Landlock/seccomp yok → node-exporter/promtail öykünmede yalnız bu yüzden geçti
- Ek (yerel aarch64, GitHub arm64 koşucusu, bulut VM): tüm testler + root sandbox/mount testleri yeşil; nats/mosquitto/redis/nginx çalışıyor, postgres 1,0 s; Landlock ABI 8 + seccomp etkin (results/2026-12-05-*-aarch64-native*.json); lisans tescilliye çevrildi (D-101)

### faz-8/06-faz8-kapisi — tamam (d9febb9)
- Ne var: scripts/gate_faz8.py (mounts, pgmounts, try, pull, armv7, pgarmv7 + Faz 7 hızlı: oci, agent); faz raporu; docs/steps/faz-9/ taslağı
- Sonraki adımın kullanacağı: docs/steps/faz-9/01-kapsam.md (kullanıcı kararıyla güncellenir)
- Çalıştır: `python3 scripts/gate_faz8.py --out results/<ad>.json` (~17 dk; root + docker + qemu-user)
- Ölçüm: 8/8 geçti (results/2026-12-05-gate-faz8.json); x86 13/20, --try 4/7, armv7 öykünme 4/4. Kart: ölçülmedi
- Açık/sorun: kapı kararı: Devam (D-102); depo private yapılmalı
