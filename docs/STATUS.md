# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-32/04-faz32-kapisi
**Rapor sayacı:** 3/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-13-faz-31-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM), Faz 12 (2026-12-07, x86 + aarch64 bulut VM), Faz 13 (2026-12-07, x86 + aarch64 bulut VM), Faz 14 (2026-12-07, x86 + aarch64 bulut VM), Faz 15 (2026-12-08, x86 + aarch64 bulut VM), Faz 16 (2026-12-08, x86 + aarch64 bulut VM), Faz 17 (2026-12-08, x86 + aarch64 bulut VM), Faz 18 (2026-12-08, x86), Faz 19 (2026-12-08, x86), Faz 20 (2026-12-09, x86), Faz 21 (2026-12-09, x86), Faz 22 (2026-12-10, x86), Faz 23 (2026-12-10, x86), Faz 24 (2026-12-10, x86), Faz 25 (2026-12-11, x86), Faz 26 (2026-12-11, x86), Faz 27 (2026-12-12, x86), Faz 28 (2026-12-12, x86), Faz 29 (2026-12-12, x86), Faz 30 (2026-12-13, x86), Faz 31 (2026-12-13, x86)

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
| 32 | Sahada güven: kademeli yapılandırma, aylık saha raporu, içe aktarma ayrıntısı | 4 | aktif (kapı: devam, D-207) |

## Faz 32

**Sahada güven: yapılandırma değişikliği dalgalarla ve durdurulabilir, saha başına aylık erişilebilirlik raporu, içe aktarmada cihaz başına ayrıntı ve karar arşivi (kapı kararı: devam, D-207). Kart yok (D-049): ölçümler x86.**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kademeli-yapilandirma](steps/faz-32/01-kademeli-yapilandirma.md) | tamam | (67b5384) |
| [02-saha-sla-raporu](steps/faz-32/02-saha-sla-raporu.md) | tamam | (8b35aec) |
| [03-ice-aktarma-ayrintisi](steps/faz-32/03-ice-aktarma-ayrintisi.md) | tamam | (bu commit) |
| [04-faz32-kapisi](steps/faz-32/04-faz32-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)
- Yedekte tabloları kilit altında kopyalamak (faz-30/05): kilit 28–132 ms, +236 MB; yerine cihazlar parça parça yazıldı.

## Devir notları (son 3)

### faz-32/03-ice-aktarma-ayrintisi — tamam (bu commit)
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
