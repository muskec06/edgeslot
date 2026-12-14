# Faz 33 — tablo ve eski devir notları

## Faz 33

**Değişikliğin kanıtı: yapılandırma revizyon farkı, aylık saha raporunun dondurulup denetim zincirine bağlanması, sahada en kötü cihazlar (kapı kararı: devam, D-211). Kart yok (D-049): ölçümler x86.**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-revizyon-farki](steps/faz-33/01-revizyon-farki.md) | tamam | (d430be2) |
| [02-aylik-rapor-kaydi](steps/faz-33/02-aylik-rapor-kaydi.md) | tamam | (783116f) |
| [03-cihaz-erisilebilirligi](steps/faz-33/03-cihaz-erisilebilirligi.md) | tamam | (fb80d3c) |
| [04-faz33-kapisi](steps/faz-33/04-faz33-kapisi.md) | tamam | (cefba71) |

## Eski devir notları

### faz-33/01-revizyon-farki — tamam (d430be2)
- Ne var: diff.rs (`lines`, `hunks`, `unified`, `view`, `MAX_CELLS`), configs.rs `config_diff` (`GET configs/<id>/diff?from=&to=&device=`), panel Changes kartı: önce onay bekleyen revizyon, +/− sayısı, etiket değişkenli sette "as <cihaz> gets it"; panel lineDiff son satır sonunu sunucu gibi sayar
- Sonraki adımın kullanacağı: `diff::view` (rapor dosyası karşılaştırması gerekirse)
- Çalıştır: `cargo test -p edgeslot-fleet --lib diffs_of_revisions`
- Ölçüm (x86): demo + `--require-approval`: öneri rev 2 ↔ rev 1 +4 −3, cihaz için doldurulmuş fark; panel hatasız (`results/2026-12-14-config-diff.json`, results/panel/2026-12-14-*config-diff*.png)
- Karar: D-212


### faz-33/02-aylik-rapor-kaydi — tamam (783116f)
- Ne var: monthly.rs (`Frozen` kaydı `reports`, `compute`, `csv`, `sites_report`, `reports_tick`, `post_report`; daily.rs'den taşındı), olay `sites.report` (iki SHA-256), alarm türü `sites.report` (webhook, seçici yalnız `--history-by` değeri), `format=frozen`, panel dondurulmuş ay kutusu + JSON indirme; Faz 21 kararları arşive
- Sonraki adımın kullanacağı: `monthly::compute(d, by, month, today, only)`, `Frozen`
- Çalıştır: `cargo test -p edgeslot-fleet --lib frozen_once`
- Ölçüm (x86): demo 2026-10/11 başlangıçta donduruldu; indirilen CSV/JSON özeti olaydakiyle aynı, verify-events zincir sağlam (`results/2026-12-14-sites-report-frozen.json`)
- Karar: D-213
- Açık/sorun: e-posta ile gönderim yok (dış hizmet, kullanıcı kararı); webhook uçtan uca değil birim testinde


### faz-33/03-cihaz-erisilebilirligi — tamam (fb80d3c)
- Ne var: devdays.rs (`DevDays` 35 günlük halka, `add`, `add_outage`, `put/read`, `merge`, `worst`), `Data.dev_days`, history.bin biçim 4, `sites/report?site=V`, panelde saha satırı açılır
- Sonraki adımın kullanacağı: `devdays::worst(map, devices, first, next, n)`, rapor `site` alanı
- Çalıştır: `cargo run -p edgeslot-fleet --release --example device_days`
- Ölçüm (x86, 10 000 cihaz): +3,4 MB bellek, history.bin +4,4 MB (+34 ms yazım), günlük kaydı +310 KB, liste 1,3 ms (`results/2026-12-14-site-devices.json`)
- Karar: D-214; yayın zamanlaması D-215
- Açık/sorun: her günlük kaydı 10k cihazda +310 KB; süren kesinti en uzun süreye bütün sayılır


### faz-33/04-faz33-kapisi — tamam (cefba71)
- Ne var: scripts/gate_faz33.py (`check_config_diff`, `check_frozen_report`, `check_site_devices` + Faz 32..24 kontrolleri), faz sonu raporu, Faz 34 adımları
- Sonraki adımın kullanacağı: gate_faz33 kontrolleri (gate_faz34 içe aktarır)
- Çalıştır: `python3 scripts/gate_faz33.py --out results/<tarih>-gate-faz33.json`
- Ölçüm (x86): 33/33; yedekte en uzun nabız 40,9 ms; birim 119/113/90; musl 3,14 MB, panel 263 KB
- Karar: D-216 (devam; arşivde, kapı kayıtları)

