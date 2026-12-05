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

### faz-7/03-dusuk-port — tamam (3e8837d)
- Ne var: manifest `needs.bind_low_ports` (yalnız net open); supervisor.rs `ChildSetup.bind_low` (keep-caps → setuid → capset → ambient); import 1024 altı portta yazar; testee `low-port-probe`
- Sonraki adımın kullanacağı: değişmedi; import_batch sonuçları results/2026-12-05-import-batch-lowport.json
- Çalıştır: `cargo test -p edgeslotd --test sandbox low_ports` (root gerekir)
- Ölçüm (x86): değişikliksiz çalışan 8→11/20 (caddy, traefik, coredns). Kart: ölçülmedi
- Karar: D-092 (D-089'un port kısmı değişti)
- Açık/sorun: nginx derlenmiş `/etc/nginx/nginx.conf` yolunu arıyor (`-c` gerekir)
