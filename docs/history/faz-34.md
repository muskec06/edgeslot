# Faz 34 — tablo ve eski devir notları

## Faz 34

**Yayına hazırlık: filo sunucusunun imzalı dağıtımı ve kurulumu, sürüm yükseltme ve geri dönüş, yayın öncesi güvenlik gözden geçirmesi, belgeler ve ilk kurulum; kapıda yayın kararı (D-215, D-216). Kart yok (D-049): ölçümler x86.**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-sunucu-dagitimi](steps/faz-34/01-sunucu-dagitimi.md) | tamam | (0eff14d) |
| [02-surum-yukseltme](steps/faz-34/02-surum-yukseltme.md) | tamam | (a58c460) |
| [03-guvenlik-gozden-gecirme](steps/faz-34/03-guvenlik-gozden-gecirme.md) | tamam | (624dca2) |
| [04-belgeler-ve-ilk-kurulum](steps/faz-34/04-belgeler-ve-ilk-kurulum.md) | tamam | (cf4b3fa) |
| [05-faz34-kapisi](steps/faz-34/05-faz34-kapisi.md) | tamam | (00b2507) |

## Eski devir notları

### faz-34/01-sunucu-dagitimi — tamam (0eff14d)
- Ne var: release.sh `edgeslot-fleet-<sürüm>.slot` (imzalı, 4 mimari) + install_fleet.sh dist'te; scripts/install_fleet.sh (doğrula, kullanıcı, veri 700, dist, systemd, ilk belirteç, yükseltme, kaldırma); `--version`/`/info` commit (`api::COMMIT`)
- Sonraki adımın kullanacağı: `sh scripts/install_fleet.sh --from <dist> --prefix <kök>`; test_install_fleet.sh (check.sh release-dry)
- Çalıştır: `sh scripts/test_install_fleet.sh <dist>`
- Ölçüm (x86): test 17/17, 21 s; sunucu slotu x86 3,14 MB (4 mimari ≈ 11,6 MB, sıkıştırmasız) (`results/2026-12-14-fleet-install.json`)
- Karar: D-217
- Açık/sorun: düz edgeslotd yalnız SHA256SUMS ile denetleniyor (install.sh ile aynı güven modeli); systemd yolu kapsayıcıda denenmedi


### faz-34/02-surum-yukseltme — tamam (a58c460)
- Ne var: upgrade.rs (`DATA_FORMAT`=1, `state`, `mark`, `backup_path`), main.rs `open_data` (serve + admin), `folder_backup`; restore klasörü işaretler; scripts/upgrade_check.py
- Sonraki adımın kullanacağı: `upgrade::state/DATA_FORMAT`; upgrade_check.py (gate_faz34 içe aktarır)
- Çalıştır: `python3 scripts/upgrade_check.py --out results/<tarih>-upgrade.json`
- Ölçüm (x86): Faz 30 sunucusu (d0bd3c8) → bu: 24 cihaz, 1 set, 5 kural, 2880 örnek aynı; olay zinciri 56 → 58 satır, verify-events geçer; yedek geri yüklenir; biçim 99 ret, klasör değişmez (`results/2026-12-14-upgrade.json`)
- Karar: D-218; DECISIONS'tan Faz 22–23 kararları arşive
- Açık/sorun: Faz 34/02 öncesi ikililer işareti bilmez (belgede); upgrade_check eski commit derlediği için check.sh'ta değil, kapıda

### faz-34/03-guvenlik-gozden-gecirme — tamam (624dca2)
- Ne var: scripts/scope_scan.py (38 GET yolu × kapsamlı operatör/izleyici, anonim, izleyici yazmaları; yönetici kontrolü), panel_xss_check fark kartı + saha cihazları, install_fleet.sh seçenek doğrulaması, SECURITY.md "Audit faz-34/03"
- Sonraki adımın kullanacağı: scope_scan.py ve panel_xss_check.py (check.sh'ta; gate_faz34 içe aktarır)
- Çalıştır: `python3 scripts/scope_scan.py --out results/<tarih>-scope-scan.json`
- Ölçüm (x86): 152 istek, sızıntı 0, beklenmeyen 0; XSS 11 sayfada metin, 0 öğe; bağımlılık 26 crate, 0 uyarı; unsafe değişmedi
- Bulgu: install_fleet.sh seçenek değeri birim dosyasına satır ekleyebiliyordu → URL karakterleri dışı reddediliyor (testli)
- Açık/sorun: OIDC yalnız sahte IdP ile; düz edgeslotd yalnız SHA256SUMS ile (belgede)
