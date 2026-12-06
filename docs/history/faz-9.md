# Faz 9 — eski devir notları

### faz-9/01-kapsam — tamam (d219fb1)
- Ne var: D-102 (kapı: devam, kapsam taslaktaki gibi); Faz 8 tablosu ve eski notlar docs/history/faz-8.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-9/02-paket-baglari.md; package.rs `extract_into`, import.rs `copy_tree`
- Karar: filo paneli, yayın, kart yine ertelendi (kullanıcı kararı)

### faz-9/02-paket-baglari — tamam (ced6323)
- Ne var: manifest.rs `Link`, `link_target_ok`; package.rs `check_links` (pack/inspect), bağlar `extract_into` sonunda; supervisor.rs çıkış borusu eklenti kullanıcısına `fchown`; import.rs `image_links` (--mounts: bağlı klasör salt okunur `source` + `[[link]]`); scripts/nginx_log_check.py
- Sonraki adımın kullanacağı: `[[link]]` (docs/MANIFEST.md), `ImgMount`, `image_mounts`
- Çalıştır: `python3 scripts/nginx_log_check.py --out results/<ad>.json` (root + ağ)
- Ölçüm (x86 konteyner): nginx erişim ve hata günlüğü plugin.log'da, iş klasöründe .log yok (results/2026-12-06-nginx-log-links.json). Kart: ölçülmedi
- Karar: D-103
- Açık/sorun: --mounts ile nginx `root` yolu `.slot/files/...` göreli yazılıyor, nginx bunu /etc/nginx önekine göre çözüp 404 veriyor (05-config-yardimi'nde ele alınmalı); /etc/nginx/modules bağı klasör dışına çıktığı için taşınmıyor
