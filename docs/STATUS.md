# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-24/02-totp-qr
**Rapor sayacı:** 1/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-10-faz-23-faz-sonu.md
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
| [01-yayin-zaman-asimi](steps/faz-24/01-yayin-zaman-asimi.md) | tamam | (bu commit) |
| [02-totp-qr](steps/faz-24/02-totp-qr.md) | bekliyor |  |
| [03-gecmis-yazim-maliyeti](steps/faz-24/03-gecmis-yazim-maliyeti.md) | bekliyor |  |
| [04-bakim-penceresi](steps/faz-24/04-bakim-penceresi.md) | bekliyor |  |
| [05-faz24-kapisi](steps/faz-24/05-faz24-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-23/05-kalici-saha-gecmisi — tamam (db3a266)
- Ne var: fleet history.rs (`App::save_history`, `load_history`, `history_bytes`, `check`; ESFHIST1 + SHA-256), metrics.rs `Enc`/`Dec`, `Metrics::encode/decode`, `preview_csv`; `serve --history-every` (300 s, 0: yalnız kapanışta), SIGTERM/SIGINT'te yazıp çıkar; yedekte `history.bin` (`admin backup --no-history`, `?history=0`); `preview?...&format=csv`, panelde grafik "CSV" bağlantısı; examples/history_size.rs
- Sonraki adımın kullanacağı: kapı `tests/serve.rs field_data_history_survives_a_restart` ve `history_size` örneğini koşabilir
- Çalıştır: `cargo test -p edgeslot-fleet --test serve field_data`
- Ölçüm: 10 000 cihaz × 8 anahtar, halkalar dolu: 198 MB, yazma 1,25 s, okuma 1,1 s (x86; results/2026-12-10-fleet-history-file.json)
- Karar: D-169 (D-148/D-157 değişti); signal-hook fleet'e eklendi (ağaçta zaten vardı)
- Açık: 10k filoda 5 dk'lık yazım günde ~57 GB (belgede uyarı, `--history-every`); kodlama sırasında metrik kilidi nabızları kısa süre bekletir (ölçülmedi)

### faz-23/06-faz23-kapisi — tamam (2db1a63)
- Ne var: scripts/gate_faz23.py (totp, history, metrics, agent_ota, rollout, runtime, security, units, size; `--quick`); results/2026-12-10-gate-faz23.json; faz raporu; docs/steps/faz-24/01..05
- Sonraki adımın kullanacağı: gate_faz23 içindeki `totp()`, `check_*` işlevleri faz 24 kapısında yeniden kullanılabilir
- Çalıştır: `python3 scripts/gate_faz23.py --quick` (tam: ~10 dk)
- Ölçüm: 8/8; /metrics 10 000 cihazda medyan 12,1 ms; history.bin 198 MB, yazma 1,8 s (x86)
- Karar: D-170 (devam, Faz 24)
- Açık: edgeslotd OTA'sı filo yayınıyla uçtan uca birlikte denenmedi (parçalar ayrı testlerde)

### faz-24/01-yayin-zaman-asimi — tamam (bu commit)
- Ne var: fleet rollouts.rs `TargetState::TimedOut`, `Rollout.deadline` + `Rollout::deadline()` (varsayılan timeout + 3×soak + 600), devam ettirmede duraklama süresi `since`'e eklenir; users.rs `Limiter::with_tries`, `NAME_TRIES`; api.rs `user_limiter` (ad+adres), `name_limiter` (100/dk), `code_limiter`; panel "Timed out" durumu, sağlık kutucuğunda deadline
- Sonraki adımın kullanacağı: yok (02 panel JS)
- Çalıştır: `cargo test -p edgeslot-fleet --lib stuck_on_trial one_address_cannot`
- Ölçüm: yok
- Karar: D-171; SECURITY.md F6 güncellendi
- Açık: soak süresi cihaz çevrimdışı olsa da dolar (son nabız eski kalsa da sağlıklı sayılabilir); çok adresli saldırı adı dakikalık kilitleyebilir
