# Faz 7 — devir notları (arşiv)

### faz-7/01-kapsam — tamam (02d5c7f)
- Ne var: D-090 (kapı: devam, kapsam taslaktaki gibi); Faz 6 tablosu ve eski notlar docs/history/faz-6.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-7/02-imaj-duzeni.md; import.rs; results/2026-12-05-import-batch.json
- Karar: filo paneli ve yayın yine ertelendi (kullanıcı kararı)

### faz-7/02-imaj-duzeni — tamam (d596eeb)
- Ne var: manifest `work_dirs`; supervisor.rs `make_work_dirs` (O_NOFOLLOW), `link_slot` (`.slot`); import.rs `config_paths`, `relocate`, `copy_tree`, `default_config`
- Sonraki adımın kullanacağı: `work_dirs`, `.slot/files/...` göreli yolları; DOCKER.md neden tablosu
- Çalıştır: `python3 scripts/import_batch.py --out results/<ad>.json` (~10 dk)
- Ölçüm (x86): değişikliksiz çalışan 5→8/20 (prometheus, loki, mosquitto eklendi) (results/2026-12-05-import-batch-layout.json). Kart: ölçülmedi
- Karar: D-091
- Açık/sorun: vector bayrağı metinde görünmüyor; telegraf imaj yapılandırmasında çıkış yok; 4 imaj düşük port (03)
