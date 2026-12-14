# Faz 34 — tablo ve eski devir notları

## Eski devir notları

### faz-34/01-sunucu-dagitimi — tamam (0eff14d)
- Ne var: release.sh `edgeslot-fleet-<sürüm>.slot` (imzalı, 4 mimari) + install_fleet.sh dist'te; scripts/install_fleet.sh (doğrula, kullanıcı, veri 700, dist, systemd, ilk belirteç, yükseltme, kaldırma); `--version`/`/info` commit (`api::COMMIT`)
- Sonraki adımın kullanacağı: `sh scripts/install_fleet.sh --from <dist> --prefix <kök>`; test_install_fleet.sh (check.sh release-dry)
- Çalıştır: `sh scripts/test_install_fleet.sh <dist>`
- Ölçüm (x86): test 17/17, 21 s; sunucu slotu x86 3,14 MB (4 mimari ≈ 11,6 MB, sıkıştırmasız) (`results/2026-12-14-fleet-install.json`)
- Karar: D-217
- Açık/sorun: düz edgeslotd yalnız SHA256SUMS ile denetleniyor (install.sh ile aynı güven modeli); systemd yolu kapsayıcıda denenmedi

