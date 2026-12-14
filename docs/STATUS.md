# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-34/04-belgeler-ve-ilk-kurulum
**Rapor sayacı:** 3/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-14-faz-33-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM), Faz 12 (2026-12-07, x86 + aarch64 bulut VM), Faz 13 (2026-12-07, x86 + aarch64 bulut VM), Faz 14 (2026-12-07, x86 + aarch64 bulut VM), Faz 15 (2026-12-08, x86 + aarch64 bulut VM), Faz 16 (2026-12-08, x86 + aarch64 bulut VM), Faz 17 (2026-12-08, x86 + aarch64 bulut VM), Faz 18 (2026-12-08, x86), Faz 19 (2026-12-08, x86), Faz 20 (2026-12-09, x86), Faz 21 (2026-12-09, x86), Faz 22 (2026-12-10, x86), Faz 23 (2026-12-10, x86), Faz 24 (2026-12-10, x86), Faz 25 (2026-12-11, x86), Faz 26 (2026-12-11, x86), Faz 27 (2026-12-12, x86), Faz 28 (2026-12-12, x86), Faz 29 (2026-12-12, x86), Faz 30 (2026-12-13, x86), Faz 31 (2026-12-13, x86), Faz 32 (2026-12-14, x86), Faz 33 (2026-12-14, x86)

## Fazlar

| Faz | Ad | Adım | Durum |
| --- | --- | --- | --- |
| 0 | Çekirdek kanıtı | 7 | tamam |
| 1 | Gerçek kart, gerçek protokol | 11 | tamam (sanal; kart ölçülmedi) |
| 2 | Paket ve güncelleme | 7 | tamam (sanal; kart ölçülmedi) |
| 3 | Yayın | 6 | tamam (sanal; yayın yapılmadı, D-062) |
| 4 | Depo, sanal kart v2, Docker içe aktarma | 9 | tamam (sanal; kart ölçülmedi) |
| 5 | glibc/podman imajları, ajan belleği, gerçek init | 6 | tamam (sanal; kart ölçülmedi) |
| 6 | Fark güncellemesi, OCI ajanı, durum raporu, import eksikleri | 7 | tamam (sanal; kart ölçülmedi) |
| 7 | İmaj düzeni, düşük port, OCI farkı | 9 | tamam (sanal; kart ölçülmedi) |
| 8 | İmaj görünümü, import denemesi, pull farkı, ARM öykünmesi | 6 | tamam (sanal + ARM öykünme/VM; kart ölçülmedi) |
| 9 | Paket bağları, kök olmayan görünüm, yerel ARM ölçümü, config yardımı | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 10 | Başlatma sırası, compose, ayrı kullanıcı, veri bağlama | 6 | tamam (x86; kart ölçülmedi) |
| 11 | Compose adları, kök olmayan /dev, giriş betiği env, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 12 | Hazır işareti, AppArmor profili, gerçek compose, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 13 | Compose podman yolu, giriş betiği kurulumu, devices, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 14 | Container soket izni, bağlı dosyalar, imaj çekme sınırı, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 15 | Container yolunda aygıt, motor soketi grubu, önbellek budama, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 16 | Geçici klasörler, compose env_file/user, bellek sınırı, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 17 | Compose değişkenleri, secrets/configs, yerel sınır cgroup v2, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 18 | Filo sunucusu, cihaz kaydı, web paneli | 6 | tamam (x86; kart ölçülmedi) |
| 19 | OTA ve uzaktan yapılandırma | 7 | tamam (x86; kart ölçülmedi) |
| 20 | Ürünleşme: roller, uyarılar, günlük, kurulum, demo | 6 | tamam (x86; kart ölçülmedi) |
| 21 | Operasyon derinliği ve ölçek | 6 | tamam (x86; kart ölçülmedi) |
| 22 | Anlık kanal ve büyük filo | 8 | tamam (x86; kart ölçülmedi) |
| 23 | Çalışma zamanı OTA, iki aşamalı giriş, gözlem | 6 | tamam (x86; kart ölçülmedi) |
| 24 | Sahada işletme: yayın zaman aşımı, TOTP QR, geçmiş maliyeti, bakım penceresi | 5 | tamam (x86; kart ölçülmedi) |
| 25 | Uç güvenlik denetimi 2, webhook DNS, yük altında geçmiş, pencere görünürlüğü | 5 | tamam (x86; kart ölçülmedi) |
| 26 | Kurumsal güven: gecikme kaynağı, kurulumda sunucu anahtarı, iki kişi onayı, zincirli denetim kaydı | 5 | tamam (x86; kart ölçülmedi) |
| 27 | Güvenin kalıntıları: kısa kilit, test klasörleri, onay kapsamı, zincir sabitleme | 5 | tamam (x86; kart ölçülmedi) |
| 28 | Ölçek ve onay akışı: akışla anlık görüntü, onaylı toplu eylem, onay bildirimi, denetim görünürlüğü | 5 | tamam (x86; kart ölçülmedi) |
| 29 | Kurumsal işletme: akışla yedek, kilit kök nedeni, etiket kapsamlı roller, denetim raporu | 6 | tamam (x86; kart ölçülmedi) |
| 30 | Kurumsal kimlik ve saha yönetimi: kapsamlı geçmiş, toplu etiket, anahtar süresi, OIDC, yedek kalıntıları | 7 | tamam (x86; kart ölçülmedi) |
| 31 | Saha ölçeğinde işletme: sahalar görünümü, etiket değişkenleri, oturum yönetimi, toplu olay özeti | 5 | tamam (x86; kart ölçülmedi) |
| 32 | Sahada güven: kademeli yapılandırma, aylık saha raporu, içe aktarma ayrıntısı | 4 | tamam (x86; kart ölçülmedi) |
| 33 | Değişikliğin kanıtı: revizyon farkı, dondurulmuş aylık rapor, en kötü cihazlar | 4 | tamam (x86; kart ölçülmedi) |
| 34 | Yayına hazırlık: sunucu dağıtımı, yükseltme, güvenlik, belgeler | 5 | aktif (kapı: devam, D-216) |

## Faz 34

**Yayına hazırlık: filo sunucusunun imzalı dağıtımı ve kurulumu, sürüm yükseltme ve geri dönüş, yayın öncesi güvenlik gözden geçirmesi, belgeler ve ilk kurulum; kapıda yayın kararı (D-215, D-216). Kart yok (D-049): ölçümler x86.**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-sunucu-dagitimi](steps/faz-34/01-sunucu-dagitimi.md) | tamam | (0eff14d) |
| [02-surum-yukseltme](steps/faz-34/02-surum-yukseltme.md) | tamam | (a58c460) |
| [03-guvenlik-gozden-gecirme](steps/faz-34/03-guvenlik-gozden-gecirme.md) | tamam | (bu commit) |
| [04-belgeler-ve-ilk-kurulum](steps/faz-34/04-belgeler-ve-ilk-kurulum.md) | bekliyor |  |
| [05-faz34-kapisi](steps/faz-34/05-faz34-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın zamanı Claude'da (D-215): Faz 33 kapısı + Faz 34 yayına hazırlık; lisans türü ve ad/marka çakışması o adımda size sorulacak.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)
- Yedekte tabloları kilit altında kopyalamak (faz-30/05): kilit 28–132 ms, +236 MB; yerine cihazlar parça parça yazıldı.

## Devir notları (son 3)

### faz-34/03-guvenlik-gozden-gecirme — tamam (bu commit)
- Ne var: scripts/scope_scan.py (38 GET yolu × kapsamlı operatör/izleyici, anonim, izleyici yazmaları; yönetici kontrolü), panel_xss_check fark kartı + saha cihazları, install_fleet.sh seçenek doğrulaması, SECURITY.md "Audit faz-34/03"
- Sonraki adımın kullanacağı: scope_scan.py ve panel_xss_check.py (check.sh'ta; gate_faz34 içe aktarır)
- Çalıştır: `python3 scripts/scope_scan.py --out results/<tarih>-scope-scan.json`
- Ölçüm (x86): 152 istek, sızıntı 0, beklenmeyen 0; XSS 11 sayfada metin, 0 öğe; bağımlılık 26 crate, 0 uyarı; unsafe değişmedi
- Bulgu: install_fleet.sh seçenek değeri birim dosyasına satır ekleyebiliyordu → URL karakterleri dışı reddediliyor (testli)
- Açık/sorun: OIDC yalnız sahte IdP ile; düz edgeslotd yalnız SHA256SUMS ile (belgede)

### faz-34/02-surum-yukseltme — tamam (a58c460)
- Ne var: upgrade.rs (`DATA_FORMAT`=1, `state`, `mark`, `backup_path`), main.rs `open_data` (serve + admin), `folder_backup`; restore klasörü işaretler; scripts/upgrade_check.py
- Sonraki adımın kullanacağı: `upgrade::state/DATA_FORMAT`; upgrade_check.py (gate_faz34 içe aktarır)
- Çalıştır: `python3 scripts/upgrade_check.py --out results/<tarih>-upgrade.json`
- Ölçüm (x86): Faz 30 sunucusu (d0bd3c8) → bu: 24 cihaz, 1 set, 5 kural, 2880 örnek aynı; olay zinciri 56 → 58 satır, verify-events geçer; yedek geri yüklenir; biçim 99 ret, klasör değişmez (`results/2026-12-14-upgrade.json`)
- Karar: D-218; DECISIONS'tan Faz 22–23 kararları arşive
- Açık/sorun: Faz 34/02 öncesi ikililer işareti bilmez (belgede); upgrade_check eski commit derlediği için check.sh'ta değil, kapıda

### faz-34/01-sunucu-dagitimi — tamam (0eff14d)
- Ne var: release.sh `edgeslot-fleet-<sürüm>.slot` (imzalı, 4 mimari) + install_fleet.sh dist'te; scripts/install_fleet.sh (doğrula, kullanıcı, veri 700, dist, systemd, ilk belirteç, yükseltme, kaldırma); `--version`/`/info` commit (`api::COMMIT`)
- Sonraki adımın kullanacağı: `sh scripts/install_fleet.sh --from <dist> --prefix <kök>`; test_install_fleet.sh (check.sh release-dry)
- Çalıştır: `sh scripts/test_install_fleet.sh <dist>`
- Ölçüm (x86): test 17/17, 21 s; sunucu slotu x86 3,14 MB (4 mimari ≈ 11,6 MB, sıkıştırmasız) (`results/2026-12-14-fleet-install.json`)
- Karar: D-217
- Açık/sorun: düz edgeslotd yalnız SHA256SUMS ile denetleniyor (install.sh ile aynı güven modeli); systemd yolu kapsayıcıda denenmedi

