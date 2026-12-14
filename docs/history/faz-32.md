# Faz 32 — tablo ve eski devir notları

## Faz 32

**Sahada güven: yapılandırma değişikliği dalgalarla ve durdurulabilir, saha başına aylık erişilebilirlik raporu, içe aktarmada cihaz başına ayrıntı ve karar arşivi (kapı kararı: devam, D-207). Kart yok (D-049): ölçümler x86.**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kademeli-yapilandirma](steps/faz-32/01-kademeli-yapilandirma.md) | tamam | (67b5384) |
| [02-saha-sla-raporu](steps/faz-32/02-saha-sla-raporu.md) | tamam | (8b35aec) |
| [03-ice-aktarma-ayrintisi](steps/faz-32/03-ice-aktarma-ayrintisi.md) | tamam | (f70dcb8) |
| [04-faz32-kapisi](steps/faz-32/04-faz32-kapisi.md) | tamam | (bu commit) |

### faz-32/01-kademeli-yapilandirma — tamam (67b5384)
- Ne var: configs.rs (`Plan::of`, `Staged{rank,floor,base,down}`, `ConfigSet::target/staged`, `stage`, `advance`, `configs_tick`, `POST configs/<id>/rollout`), alarm `config.halted`, panel dalga kartı + kaydetmede dalga/soak; edgeslotd: yapılandırma damgası backoff/failed eklentiyi de başlatır; testee `config-crash`
- Sonraki adımın kullanacağı: `Stage`, `config.wave/staged/halted` olayları, scripts/config_waves.py
- Çalıştır: `python3 scripts/config_waves.py --out results/<tarih>-config-waves.json`
- Ölçüm (x86): 4 gerçek kart 8/8; dalga 1 1,6 s, dalga 2 6,7 s (soak 3 s), çökme ile durma 10,7 s, dalga 3 rev 1'de kaldı, geri alma 3,6 s (`results/2026-12-13-config-waves.json`)
- Karar: D-208
- Açık/sorun: çökme ölçütü yeniden başlatma sayısı + failed/backoff (dalga başında zaten çökükse tek başına durdurmaz)
