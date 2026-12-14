# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-35/00b-filo-depo-tasima (kullanıcı onayı bekliyor: ad + gizli depo; onaysız 01'e geçilmez)
**Rapor sayacı:** 1/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-14-faz-34-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM), Faz 12 (2026-12-07, x86 + aarch64 bulut VM), Faz 13 (2026-12-07, x86 + aarch64 bulut VM), Faz 14 (2026-12-07, x86 + aarch64 bulut VM), Faz 15 (2026-12-08, x86 + aarch64 bulut VM), Faz 16 (2026-12-08, x86 + aarch64 bulut VM), Faz 17 (2026-12-08, x86 + aarch64 bulut VM), Faz 18 (2026-12-08, x86), Faz 19 (2026-12-08, x86), Faz 20 (2026-12-09, x86), Faz 21 (2026-12-09, x86), Faz 22 (2026-12-10, x86), Faz 23 (2026-12-10, x86), Faz 24 (2026-12-10, x86), Faz 25 (2026-12-11, x86), Faz 26 (2026-12-11, x86), Faz 27 (2026-12-12, x86), Faz 28 (2026-12-12, x86), Faz 29 (2026-12-12, x86), Faz 30 (2026-12-13, x86), Faz 31 (2026-12-13, x86), Faz 32 (2026-12-14, x86), Faz 33 (2026-12-14, x86), Faz 34 (2026-12-14, x86)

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
| 34 | Yayına hazırlık: sunucu dağıtımı, yükseltme, güvenlik, belgeler | 5 | tamam (x86; kart ölçülmedi; yayın ertelendi, D-220) |
| 35 | Yayının kalan açıkları: systemd altında sunucu, küçük günlük kaydı, CI sürüm derlemesi | 4 | aktif (kapı: devam, D-220) |

## Faz 35

**Yayının kalan açıkları: filo sunucusu gerçek init (systemd) altında, geçmiş günlük kaydını küçültme, sürüm derlemesinin CI'da tekrarı; kapıda yayın sorusu yeniden (D-220). Kart yok (D-049): ölçümler x86.**

| Adım | Durum | Commit |
| --- | --- | --- |
| [00a-filo-depo-hazirlik](steps/faz-35/00a-filo-depo-hazirlik.md) | tamam | (bu commit) |
| [00b-filo-depo-tasima](steps/faz-35/00b-filo-depo-tasima.md) | bekliyor (kullanıcı) |  |
| [01-systemd-ile-sunucu](steps/faz-35/01-systemd-ile-sunucu.md) | bekliyor |  |
| [02-gunluk-kaydi-kucultme](steps/faz-35/02-gunluk-kaydi-kucultme.md) | bekliyor |  |
| [03-surum-otomasyonu](steps/faz-35/03-surum-otomasyonu.md) | bekliyor |  |
| [04-faz35-kapisi](steps/faz-35/04-faz35-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Lisans: açık çekirdek uygulandı (D-221). Ad ön araması yapıldı (yazılımda çakışma yok; Xico Lighting'in EDGESlot LED armatür ürün adı var; edgeslot.com park edilmiş; crates.io/PyPI/npm boş) — resmî marka (TÜRKPATENT/EUIPO/USPTO) sorgusu ve yayın onayı (Release yap / yalnız hazırla / ertele) sizde.
- Filo ayrı gizli depoya (kullanıcı kararı, D-222): ad onayı (öneri `edgeslot-fleet`), depo açma onayı, süreç belgelerinin (STATUS/steps/DECISIONS/reports/PROJECT) gizli depoya taşınması önerisi — docs/steps/faz-35/00b-filo-depo-tasima.md.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)
- Yedekte tabloları kilit altında kopyalamak (faz-30/05): kilit 28–132 ms, +236 MB; yerine cihazlar parça parça yazıldı.

## Devir notları (son 3)

### faz-35/00a-filo-depo-hazirlik — tamam (bu commit)
- Ne var: scripts/split_fleet.py (gizli deponun ağacı: subtree geçmişi 76 commit, git bağımlılığı sabit commit'te, gömülü install.sh kopyası + yeni depoda sync_runtime.sh, ajan testi tests/agent.rs, 32 betik, FLEET.md, filo sonuçları, kendi check.sh'ı)
- Sonraki adımın kullanacağı: `python3 scripts/split_fleet.py --out <d> [--rev <push edilmiş commit>]`; açık taraf listesi 00b dosyasında
- Çalıştır: üretilen ağaçta `bash scripts/check.sh`
- Ölçüm (x86): üretilen ağaçta check temiz (fmt, clippy, 3 musl hedefi, birim + ajan testleri, scope-scan, panel-xss)
- Karar: D-222 (ad önerisi edgeslot-fleet; açık depo geçmişi yeniden yazılmaz)
- Açık/sorun: açık depoda ajan–sunucu uçtan uca testi kalmaz → gizli depoda gece açık main'e karşı koşulacak

### faz-34/05-faz34-kapisi — tamam (00b2507)
- Ne var: scripts/gate_faz34.py (`check_install_fleet`, `check_upgrade`, `check_scope_scan`, `check_panel_xss`, `check_docs` + Faz 33..24), faz sonu raporu, Faz 35 adımları; gate_faz27 `check_tmp` claude-* dosyalarını saymaz
- Sonraki adımın kullanacağı: gate_faz34 kontrolleri (gate_faz35 içe aktarır)
- Çalıştır: `python3 scripts/gate_faz34.py --out results/<tarih>-gate-faz34.json`
- Ölçüm (x86): 38/38 (tmp yeniden koşuldu); yedekte en uzun nabız 39,2 ms; birim 120/113/90; musl 3,15 MB
- Karar: D-220 (devam; yayın ertelendi — lisans ve ad yanıtsız)

### faz-34/04-belgeler-ve-ilk-kurulum — tamam (cf4b3fa)
- Ne var: README "Fleet manager" (depo → sunucu → kayıt → site yapılandırması, doc-check'li blok, ekran görüntüsü), doc_check.py `check_refs` (scripts/ yolları, FLEET.md API satırları ↔ sunucu yolları), CHANGELOG.md, ara rapor
- Sonraki adımın kullanacağı: `python3 scripts/doc_check.py` (gate_faz34), CHANGELOG 0.1.0 bölümü
- Çalıştır: `python3 scripts/doc_check.py README.md`
- Ölçüm (x86): 2 blok geçer; 62 betik + 74 API referansı geçerli; sahte yol yakalanır
- Karar: D-219 (ilk yayın 0.1.0)
