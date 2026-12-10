# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-24/01-yayin-zaman-asimi
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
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
| [01-yayin-zaman-asimi](steps/faz-24/01-yayin-zaman-asimi.md) | bekliyor |  |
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

### faz-23/04-sunucu-gozlemi — tamam (2d3ab19)
- Ne var: fleet observe.rs (`Stats::record`, `class`, `OPEN`, `App::metrics_text`, `App::ready`, `Lock`, `find_last_backup`); api.rs `GET /metrics` (her rolden token), `GET /readyz`, `handle` istek sayar; http.rs okuyucu açık bağlantıyı sayar; `serve --metrics-listen ADDR` (tokensız, yalnız /metrics + probe'lar); FLEET.md "Monitoring the server" (kazıma + 2 uyarı kuralı)
- Sonraki adımın kullanacağı: yok (05 metrics.rs halkalarını diske yazar)
- Çalıştır: `cargo test -p edgeslot-fleet --lib observe metrics_need`
- Ölçüm: 10 000 demo cihazda `/metrics` medyan 13,6 ms, p95 18,9 ms (x86, hedef < 50 ms; results/2026-12-10-fleet-metrics.json)
- Karar: D-168; veri klasörü kilidi zaten vardı (serve.lock), readyz onun dosyasının yerinde olduğuna bakar
- Açık: istek sayaçları her açılışta sıfırlanır; yedek zamanı yalnız sunucu üzerinden alınan yedeği görür (`--data` ile çevrimdışı yedek sayılmaz)

### faz-23/05-kalici-saha-gecmisi — tamam (db3a266)
- Ne var: fleet history.rs (`App::save_history`, `load_history`, `history_bytes`, `check`; ESFHIST1 + SHA-256), metrics.rs `Enc`/`Dec`, `Metrics::encode/decode`, `preview_csv`; `serve --history-every` (300 s, 0: yalnız kapanışta), SIGTERM/SIGINT'te yazıp çıkar; yedekte `history.bin` (`admin backup --no-history`, `?history=0`); `preview?...&format=csv`, panelde grafik "CSV" bağlantısı; examples/history_size.rs
- Sonraki adımın kullanacağı: kapı `tests/serve.rs field_data_history_survives_a_restart` ve `history_size` örneğini koşabilir
- Çalıştır: `cargo test -p edgeslot-fleet --test serve field_data`
- Ölçüm: 10 000 cihaz × 8 anahtar, halkalar dolu: 198 MB, yazma 1,25 s, okuma 1,1 s (x86; results/2026-12-10-fleet-history-file.json)
- Karar: D-169 (D-148/D-157 değişti); signal-hook fleet'e eklendi (ağaçta zaten vardı)
- Açık: 10k filoda 5 dk'lık yazım günde ~57 GB (belgede uyarı, `--history-every`); kodlama sırasında metrik kilidi nabızları kısa süre bekletir (ölçülmedi)

### faz-23/06-faz23-kapisi — tamam (bu commit)
- Ne var: scripts/gate_faz23.py (totp, history, metrics, agent_ota, rollout, runtime, security, units, size; `--quick`); results/2026-12-10-gate-faz23.json; faz raporu; docs/steps/faz-24/01..05
- Sonraki adımın kullanacağı: gate_faz23 içindeki `totp()`, `check_*` işlevleri faz 24 kapısında yeniden kullanılabilir
- Çalıştır: `python3 scripts/gate_faz23.py --quick` (tam: ~10 dk)
- Ölçüm: 8/8; /metrics 10 000 cihazda medyan 12,1 ms; history.bin 198 MB, yazma 1,8 s (x86)
- Karar: D-170 (devam, Faz 24)
- Açık: edgeslotd OTA'sı filo yayınıyla uçtan uca birlikte denenmedi (parçalar ayrı testlerde)
