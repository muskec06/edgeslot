# Faz 32 — tablo ve eski devir notları

## Faz 32

**Sahada güven: yapılandırma değişikliği dalgalarla ve durdurulabilir, saha başına aylık erişilebilirlik raporu, içe aktarmada cihaz başına ayrıntı ve karar arşivi (kapı kararı: devam, D-207). Kart yok (D-049): ölçümler x86.**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kademeli-yapilandirma](steps/faz-32/01-kademeli-yapilandirma.md) | tamam | (67b5384) |
| [02-saha-sla-raporu](steps/faz-32/02-saha-sla-raporu.md) | tamam | (8b35aec) |
| [03-ice-aktarma-ayrintisi](steps/faz-32/03-ice-aktarma-ayrintisi.md) | tamam | (f70dcb8) |
| [04-faz32-kapisi](steps/faz-32/04-faz32-kapisi.md) | tamam | (97f14ab) |

### faz-32/03-ice-aktarma-ayrintisi — tamam (f70dcb8)
- Ne var: store.rs `Event.changes` (`Changes`, `Tx::event_with`), groups.rs (`event_for`, `split_changes`, `EVENT_LINE_MAX` 1 MiB; içe aktarma cihaz başına [önce, sonra]), panel cihaz zaman çizelgesinde "key: önce → sonra"; DECISIONS.md 210 → 59 satır (değişmiş, Faz 0–20 ve kapı kayıtları arşivde), progress.py arşivi de sayar
- Sonraki adımın kullanacağı: `device.bulk` `changes`, `change_count`
- Çalıştır: `cargo test -p edgeslot-fleet --lib import_keeps`
- Ölçüm: 3000 cihaz × 6 uzun etiket ≥ 2 satıra bölündü, her biri ≤ 1 MiB, zincir doğrulandı; süre ölçülmedi (`results/2026-12-13-import-changes.json`)
- Karar: D-210

### faz-32/02-saha-sla-raporu — tamam (8b35aec)
- Ne var: daily.rs (`DayCount`, `add_sample`, `add_outage`, `month_days`, `date`, `sites_report`), history.bin biçim 3 (anlık + günlük kayıt), `GET sites/report?month=&format=csv` (kapsamlı hesap yalnız kendi sahası), panel `#/sites/report/<ay>` (ay seçimi, CSV, yazdırma düzeni), demo 62 gün
- Sonraki adımın kullanacağı: `daily::date`, `groups::csv_field`
- Çalıştır: `cargo run -p edgeslot-fleet --release --example daily_size`
- Ölçüm (x86): 10 000 cihaz/64 saha/400 gün: history.bin +1,07 MB, yazma +6–9 ms, günlük kayıt 2,7 KB, örnek başına 4–7 µs, +2,3 MB bellek (`results/2026-12-13-sites-report.json`)
- Karar: D-209

### faz-32/01-kademeli-yapilandirma — tamam (67b5384)
- Ne var: configs.rs (`Plan::of`, `Staged{rank,floor,base,down}`, `ConfigSet::target/staged`, `stage`, `advance`, `configs_tick`, `POST configs/<id>/rollout`), alarm `config.halted`, panel dalga kartı + kaydetmede dalga/soak; edgeslotd: yapılandırma damgası backoff/failed eklentiyi de başlatır; testee `config-crash`
- Sonraki adımın kullanacağı: `Stage`, `config.wave/staged/halted` olayları, scripts/config_waves.py
- Çalıştır: `python3 scripts/config_waves.py --out results/<tarih>-config-waves.json`
- Ölçüm (x86): 4 gerçek kart 8/8; dalga 1 1,6 s, dalga 2 6,7 s (soak 3 s), çökme ile durma 10,7 s, dalga 3 rev 1'de kaldı, geri alma 3,6 s (`results/2026-12-13-config-waves.json`)
- Karar: D-208
- Açık/sorun: çökme ölçütü yeniden başlatma sayısı + failed/backoff (dalga başında zaten çökükse tek başına durdurmaz)

### faz-32/04-faz32-kapisi — tamam (97f14ab)
- Ne var: scripts/gate_faz32.py (`check_config_waves`, `check_sites_report`, `check_import_changes` + Faz 31..24 kontrolleri), results/2026-12-14-gate-faz32.json, docs/reports/2026-12-14-faz-32-faz-sonu.md, docs/steps/faz-33/
- Sonraki adımın kullanacağı: gate_faz32 kontrolleri (gate_faz33 içe aktarır)
- Çalıştır: `python3 scripts/gate_faz32.py --out results/<tarih>-gate-faz32.json`
- Ölçüm (x86): 30/30; yedekte en uzun nabız 38,4 ms; birim 112/113/90; musl 3,05 MB, panel 254 KB
- Karar: D-211 (devam; arşivde, kapı kayıtları)
