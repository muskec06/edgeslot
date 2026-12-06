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

## Faz 9

**Paket bağları, kök olmayan görünüm, yerel ARM ölçümü, config yardımı. Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-9/01-kapsam.md) | tamam | d219fb1 |
| [02-paket-baglari](steps/faz-9/02-paket-baglari.md) | tamam | ced6323 |
| [03-kok-olmayan-gorunum](steps/faz-9/03-kok-olmayan-gorunum.md) | tamam | 5c07a15 |
| [04-arm-yerel-olcum](steps/faz-9/04-arm-yerel-olcum.md) | tamam | 3ed6cce |
| [05-config-yardimi](steps/faz-9/05-config-yardimi.md) | tamam | 684ec29 |
| [06-faz9-kapisi](steps/faz-9/06-faz9-kapisi.md) | tamam | (kapı commit) |

### faz-9/03-kok-olmayan-gorunum — tamam (5c07a15)
- Ne var: supervisor.rs `enter_userns`, `userns_maps`, `probe_userns_mount`, `userns_limits` (`features`: `user_namespace_mount`, `userns_limits`); mounts.rs `Plan::build(.., userns)`, `What::Path` (alt süreçte open_tree + dev/ino denetimi), gölge mührü, `remount_ro` (kilitli bayraklar korunur); nginx_log_check.py `--nonroot`
- Sonraki adımın kullanacağı: arm-native iş akışındaki `features` çıktısı artık userns alanlarını da veriyor
- Çalıştır: `python3 scripts/nginx_log_check.py --nonroot --out results/<ad>.json` (root başlatır, çalışma zamanı nobody)
- Ölçüm (x86 konteyner): nobody çalışma zamanında nginx --mounts çalışıyor, günlük plugin.log'da (results/2026-12-06-nginx-nonroot-mounts.json; port 80 için ip_unprivileged_port_start geçici 80). Kart: ölçülmedi
- Karar: D-104
- Açık/sorun: Ubuntu 24.04 `apparmor_restrict_unprivileged_userns=1` olan makinede userns bağlama reddedilir (ölçülmedi; GitHub arm64 koşucusunda 04'te görülecek, test orada SKIP yazar); kök olmayan yolda eklenti ayrı kullanıcıya geçmez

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

### faz-9/06-faz9-kapisi — tamam (bdabd6b)
- Ne var: scripts/gate_faz9.py (links, nonroot, try, arm [results/'tan], pgmounts, pull); faz raporu docs/reports/2026-12-06-faz-9-faz-sonu.md; docs/steps/faz-10/ taslağı
- Sonraki adımın kullanacağı: docs/steps/faz-10/01-kapsam.md (kullanıcı kararıyla güncellenir)
- Çalıştır: `python3 scripts/gate_faz9.py --out results/<ad>.json` (~10 dk; root + docker)
- Ölçüm: 6/6 geçti (results/2026-12-06-gate-faz9.json); --try 6/7, nginx 200 + günlük (kök/nobody). Kart: ölçülmedi
- Açık/sorun: kapı kararı: Devam (D-106)
