# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-24/05-faz24-kapisi
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-10-faz-24-ara.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM), Faz 12 (2026-12-07, x86 + aarch64 bulut VM), Faz 13 (2026-12-07, x86 + aarch64 bulut VM), Faz 14 (2026-12-07, x86 + aarch64 bulut VM), Faz 15 (2026-12-08, x86 + aarch64 bulut VM), Faz 16 (2026-12-08, x86 + aarch64 bulut VM), Faz 17 (2026-12-08, x86 + aarch64 bulut VM), Faz 18 (2026-12-08, x86), Faz 19 (2026-12-08, x86), Faz 20 (2026-12-09, x86), Faz 21 (2026-12-09, x86), Faz 22 (2026-12-10, x86), Faz 23 (2026-12-10, x86)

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
| 24 | Sahada işletme: yayın zaman aşımı, TOTP QR, geçmiş maliyeti, bakım penceresi | 5 | aktif (kapı: devam, D-170) |

## Faz 24

**Sahada işletme: takılan cihaz yayını bekletmez, hesap başkasınca kilitlenemez, TOTP QR ile kurulur, geçmiş dosyası diski yormaz, güncellemeler bakım penceresinde (kapı kararı: devam, D-170). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-yayin-zaman-asimi](steps/faz-24/01-yayin-zaman-asimi.md) | tamam | (dc073e8) |
| [02-totp-qr](steps/faz-24/02-totp-qr.md) | tamam | (e0c4dd5) |
| [03-gecmis-yazim-maliyeti](steps/faz-24/03-gecmis-yazim-maliyeti.md) | tamam | (a0a3c8d) |
| [04-bakim-penceresi](steps/faz-24/04-bakim-penceresi.md) | tamam | (bu commit) |
| [05-faz24-kapisi](steps/faz-24/05-faz24-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-24/02-totp-qr — tamam (e0c4dd5)
- Ne var: fleet web/qr.js (`QR.encode`, `QR.svg`, `QR.capacity`; bayt kipi, M, sürüm 1–10), web.rs `/qr.js`, index.html, hesap sayfasında QR kutusu (`.qr-box`); scripts/qr_test.js (12 sembol, kayıtlı özet + zbarimg varsa geri okuma); check.sh `panel-qr` aşaması
- Sonraki adımın kullanacağı: yok (03 history.rs'e döner)
- Çalıştır: `node scripts/qr_test.js`
- Ölçüm: yok; zbarimg 12/12 sembolü ve paneldeki QR'ı ekran görüntüsünden kurulum bağlantısıyla aynı çözdü (x86)
- Karar: D-172; zbar-tools yalnız bu kapsayıcıya apt ile kuruldu (check onsuz da geçer)
- Açık: gerçek telefon uygulamasıyla denenmedi

### faz-24/03-gecmis-yazim-maliyeti — tamam (a0a3c8d)
- Ne var: fleet history.rs `write_history` (günlük kaydı veya anlık görüntü), `save_history` → `Written {snapshot, bytes, hold}`, `JOURNAL` (history.log, `ESFJRNL1`), `records`, `measure_snapshot`, `CHUNK`=256; metrics.rs `encode(e, since, chunk)` (parçalı kilit), `apply` (yeniden oynatma, iki kez uygulanırsa değişmez); App `history_mark`; çevrimdışı yedek günlüğü de alır; examples/history_size.rs önce/sonra ölçer
- Sonraki adımın kullanacağı: yok
- Çalıştır: `cargo run -p edgeslot-fleet --release --example history_size -- 10000`
- Ölçüm (x86): 10k cihaz × 8 anahtar: kilit 163 → 4,3 ms; 5 dk yazımı 198 MB → 5,7 MB (95 ms); günde 57 → 4,8 GB; okuma 1,3 s (results/2026-12-10-fleet-history-journal.json)
- Karar: D-173; `--history-every` 300 s kaldı
- Açık: nabız yükü altında p99 ayrıca ölçülmedi (kilit tutma süresi üst sınır olarak ölçüldü)

### faz-24/04-bakim-penceresi — tamam (bu commit)
- Ne var: fleet windows.rs (`Window`, `Slot`, `open(now)` gece yarısını aşan aralık + sabit UTC ofseti, `opens_in`, `allowed(data, device, now)`, `from_body`, `window_api` GET/POST/DELETE /windows, yazma yalnız admin); store kind `windows` (yedekte); rollouts.rs `ignore_windows` (admin, yoksa 403), `WAITING`, sayım `waiting_window`, olay `rollout.waiting`; configs.rs `for_heartbeat(data, d, open)` pencere dışında içerik göndermez; panel: Rollouts sayfasında pencere kartı/formu, "Waiting for window" durumu, acil yayın kutusu
- Sonraki adımın kullanacağı: `crate::windows::allowed`
- Çalıştır: `cargo test -p edgeslot-fleet --lib windows window` · `cargo test -p edgeslot-tool --test fleet maintenance_window`
- Ölçüm: yok
- Karar: D-174
- Açık: elle pin, kanal ve uzak eylemler pencereyle tutulmaz (bilinçli); yaz saati yok (sabit ofset); bekleyen cihaz dalgayı süresiz bekletir
