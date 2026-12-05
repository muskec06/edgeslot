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
