# Faz 32 — tablo ve eski devir notları

## Faz 32

**Sahada güven: yapılandırma değişikliği dalgalarla ve durdurulabilir, saha başına aylık erişilebilirlik raporu, içe aktarmada cihaz başına ayrıntı ve karar arşivi (kapı kararı: devam, D-207). Kart yok (D-049): ölçümler x86.**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kademeli-yapilandirma](steps/faz-32/01-kademeli-yapilandirma.md) | tamam | (67b5384) |
| [02-saha-sla-raporu](steps/faz-32/02-saha-sla-raporu.md) | tamam | (8b35aec) |
| [03-ice-aktarma-ayrintisi](steps/faz-32/03-ice-aktarma-ayrintisi.md) | tamam | (f70dcb8) |
| [04-faz32-kapisi](steps/faz-32/04-faz32-kapisi.md) | tamam | (97f14ab) |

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
