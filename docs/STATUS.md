# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-25/04-pencere-gorunurlugu
**Rapor sayacı:** 3/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-10-faz-24-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM), Faz 12 (2026-12-07, x86 + aarch64 bulut VM), Faz 13 (2026-12-07, x86 + aarch64 bulut VM), Faz 14 (2026-12-07, x86 + aarch64 bulut VM), Faz 15 (2026-12-08, x86 + aarch64 bulut VM), Faz 16 (2026-12-08, x86 + aarch64 bulut VM), Faz 17 (2026-12-08, x86 + aarch64 bulut VM), Faz 18 (2026-12-08, x86), Faz 19 (2026-12-08, x86), Faz 20 (2026-12-09, x86), Faz 21 (2026-12-09, x86), Faz 22 (2026-12-10, x86), Faz 23 (2026-12-10, x86), Faz 24 (2026-12-10, x86)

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
| 25 | Uç güvenlik denetimi 2, webhook DNS, yük altında geçmiş, pencere görünürlüğü | 5 | aktif (kapı: devam, D-175) |

## Faz 25

**Güvenlik ve dayanıklılık: uç tarafın ikinci güvenlik denetimi (faz-23/24'te büyüyen ajan ve yapılandırma yolu), webhook DNS sabitleme, nabız yükünde geçmiş yazımı, bakım penceresi görünürlüğü (kapı kararı: devam, D-175). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-uc-guvenlik-denetimi-2](steps/faz-25/01-uc-guvenlik-denetimi-2.md) | tamam | (a696b97) |
| [02-webhook-dns-sabitleme](steps/faz-25/02-webhook-dns-sabitleme.md) | tamam | (9b10a76) |
| [03-nabiz-yukunde-gecmis](steps/faz-25/03-nabiz-yukunde-gecmis.md) | tamam | (bu commit) |
| [04-pencere-gorunurlugu](steps/faz-25/04-pencere-gorunurlugu.md) | bekliyor |  |
| [05-faz25-kapisi](steps/faz-25/05-faz25-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-25/01-uc-guvenlik-denetimi-2 — tamam (a696b97)
- Ne var: SECURITY.md "Audit faz-25/01" (U1–U5); edgeslot-tool fleet.rs `write_config` (.config 0750, dosya 0640, slot sahibi), `write_private` (0600: fleet-desired.json, fleet-configs.json), `MAX_ANSWER` 16 MiB (`Capped`), `read_log` O_NOFOLLOW|O_NONBLOCK, `pin_server_key`, `plain_http_warning`; main.rs `--server-key`, `<cache>/agent.lock`; install.sh `--server-key`
- Sonraki adımın kullanacağı: yok (02 sunucu tarafı)
- Çalıştır: `cargo test -p edgeslot-tool --lib fleet::` · `cargo test -p edgeslot-tool --test fleet second_agent`
- Ölçüm: yok; fuzz: 3000 rastgele yanıt + anahtarla imzalı 2000 kötü adlı yapılandırma (x86)
- Karar: D-176
- Açık: `--server-key` ve https olmadan ilk temas anahtarı belirler (uyarı var); Landlock kartta denenmedi

### faz-25/02-webhook-dns-sabitleme — tamam (9b10a76)
- Ne var: edgeslot-tool http.rs `request_to(method, url, addr, ...)` (http: doğrudan adrese; https: curl `--resolve`, SNI/sertifika adı korunur, yönlendirme izlenmez); fleet alerts.rs `checked_addrs(t, allow_local, lookup)` (bir kez çöz + denetle), `send` (denetlenen adrese gönder; çözülmeyen ad hata, yeniden denenir)
- Sonraki adımın kullanacağı: yok
- Çalıştır: `cargo test -p edgeslot-fleet --lib a_webhook_goes_to` · `cargo test -p edgeslot-tool --test https`
- Ölçüm: yok
- Karar: D-177
- Açık: sunucunun giden HTTPS vekili (https_proxy) adı kendisi çözer; vekil kapsam dışı

### faz-25/03-nabiz-yukunde-gecmis — tamam (bu commit)
- Ne var: scripts/history_load.py (10k cihazlık tam geçmiş + 10k nabız gönderen cihaz; `--history-every` 0 ile 10 karşılaştırması, sunucunun yazım satırları); examples/history_size.rs `--keep` (dolu veri klasörünü bırakır)
- Sonraki adımın kullanacağı: yok
- Çalıştır: `python3 scripts/history_load.py --devices 1000 --history 1000 --seconds 30`
- Ölçüm (x86, 4 CPU, yük üreticiyle aynı makine): nabız p99 1,9 ms (yazım yok) → 26,3 ms (10 s'de bir yazım, varsayılanın 30 katı); p50 0,47 ms; kilit ≤9 ms; 294 MB anlık görüntü 2,7 s; hata 0 (results/2026-12-11-fleet-history-load.json); hedef < 50 ms tuttu
- Karar: yok
- Açık: p99 artışının kaynağı ayrılmadı (kilit değil; CPU/disk senkronu olası); varsayılan 300 s ayrıca ölçülmedi
