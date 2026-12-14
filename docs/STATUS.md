# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-33/04-faz33-kapisi
**Rapor sayacı:** 3/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-14-faz-32-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM), Faz 12 (2026-12-07, x86 + aarch64 bulut VM), Faz 13 (2026-12-07, x86 + aarch64 bulut VM), Faz 14 (2026-12-07, x86 + aarch64 bulut VM), Faz 15 (2026-12-08, x86 + aarch64 bulut VM), Faz 16 (2026-12-08, x86 + aarch64 bulut VM), Faz 17 (2026-12-08, x86 + aarch64 bulut VM), Faz 18 (2026-12-08, x86), Faz 19 (2026-12-08, x86), Faz 20 (2026-12-09, x86), Faz 21 (2026-12-09, x86), Faz 22 (2026-12-10, x86), Faz 23 (2026-12-10, x86), Faz 24 (2026-12-10, x86), Faz 25 (2026-12-11, x86), Faz 26 (2026-12-11, x86), Faz 27 (2026-12-12, x86), Faz 28 (2026-12-12, x86), Faz 29 (2026-12-12, x86), Faz 30 (2026-12-13, x86), Faz 31 (2026-12-13, x86), Faz 32 (2026-12-14, x86)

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
| 33 | Değişikliğin kanıtı: revizyon farkı, dondurulmuş aylık rapor, en kötü cihazlar | 4 | aktif (kapı: devam, D-211) |

## Faz 33

**Değişikliğin kanıtı: yapılandırma revizyon farkı, aylık saha raporunun dondurulup denetim zincirine bağlanması, sahada en kötü cihazlar (kapı kararı: devam, D-211). Kart yok (D-049): ölçümler x86.**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-revizyon-farki](steps/faz-33/01-revizyon-farki.md) | tamam | (d430be2) |
| [02-aylik-rapor-kaydi](steps/faz-33/02-aylik-rapor-kaydi.md) | tamam | (783116f) |
| [03-cihaz-erisilebilirligi](steps/faz-33/03-cihaz-erisilebilirligi.md) | tamam | (bu commit) |
| [04-faz33-kapisi](steps/faz-33/04-faz33-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın zamanı Claude'da (D-215): Faz 33 kapısı + Faz 34 yayına hazırlık; lisans türü ve ad/marka çakışması o adımda size sorulacak.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)
- Yedekte tabloları kilit altında kopyalamak (faz-30/05): kilit 28–132 ms, +236 MB; yerine cihazlar parça parça yazıldı.

## Devir notları (son 3)

### faz-33/03-cihaz-erisilebilirligi — tamam (bu commit)
- Ne var: devdays.rs (`DevDays` 35 günlük halka, `add`, `add_outage`, `put/read`, `merge`, `worst`), `Data.dev_days`, history.bin biçim 4, `sites/report?site=V`, panelde saha satırı açılır
- Sonraki adımın kullanacağı: `devdays::worst(map, devices, first, next, n)`, rapor `site` alanı
- Çalıştır: `cargo run -p edgeslot-fleet --release --example device_days`
- Ölçüm (x86, 10 000 cihaz): +3,4 MB bellek, history.bin +4,4 MB (+34 ms yazım), günlük kaydı +310 KB, liste 1,3 ms (`results/2026-12-14-site-devices.json`)
- Karar: D-214; yayın zamanlaması D-215
- Açık/sorun: her günlük kaydı 10k cihazda +310 KB; süren kesinti en uzun süreye bütün sayılır

### faz-33/02-aylik-rapor-kaydi — tamam (783116f)
- Ne var: monthly.rs (`Frozen` kaydı `reports`, `compute`, `csv`, `sites_report`, `reports_tick`, `post_report`; daily.rs'den taşındı), olay `sites.report` (iki SHA-256), alarm türü `sites.report` (webhook, seçici yalnız `--history-by` değeri), `format=frozen`, panel dondurulmuş ay kutusu + JSON indirme; Faz 21 kararları arşive
- Sonraki adımın kullanacağı: `monthly::compute(d, by, month, today, only)`, `Frozen`
- Çalıştır: `cargo test -p edgeslot-fleet --lib frozen_once`
- Ölçüm (x86): demo 2026-10/11 başlangıçta donduruldu; indirilen CSV/JSON özeti olaydakiyle aynı, verify-events zincir sağlam (`results/2026-12-14-sites-report-frozen.json`)
- Karar: D-213
- Açık/sorun: e-posta ile gönderim yok (dış hizmet, kullanıcı kararı); webhook uçtan uca değil birim testinde

### faz-33/01-revizyon-farki — tamam (d430be2)
- Ne var: diff.rs (`lines`, `hunks`, `unified`, `view`, `MAX_CELLS`), configs.rs `config_diff` (`GET configs/<id>/diff?from=&to=&device=`), panel Changes kartı: önce onay bekleyen revizyon, +/− sayısı, etiket değişkenli sette "as <cihaz> gets it"; panel lineDiff son satır sonunu sunucu gibi sayar
- Sonraki adımın kullanacağı: `diff::view` (rapor dosyası karşılaştırması gerekirse)
- Çalıştır: `cargo test -p edgeslot-fleet --lib diffs_of_revisions`
- Ölçüm (x86): demo + `--require-approval`: öneri rev 2 ↔ rev 1 +4 −3, cihaz için doldurulmuş fark; panel hatasız (`results/2026-12-14-config-diff.json`, results/panel/2026-12-14-*config-diff*.png)
- Karar: D-212

