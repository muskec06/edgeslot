# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-22/01-anlik-kanal
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-09-faz-21-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM), Faz 12 (2026-12-07, x86 + aarch64 bulut VM), Faz 13 (2026-12-07, x86 + aarch64 bulut VM), Faz 14 (2026-12-07, x86 + aarch64 bulut VM), Faz 15 (2026-12-08, x86 + aarch64 bulut VM), Faz 16 (2026-12-08, x86 + aarch64 bulut VM), Faz 17 (2026-12-08, x86 + aarch64 bulut VM), Faz 18 (2026-12-08, x86), Faz 19 (2026-12-08, x86), Faz 20 (2026-12-09, x86), Faz 21 (2026-12-09, x86)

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
| 22 | Anlık kanal ve büyük filo | 6 | aktif (kapı: devam, D-153) |

## Faz 22

**Anlık kanal ve büyük filo: cihaza saniyeler içinde ulaşan istekler, yeni konulu eklentinin yeniden başlatmasız kurulumu, 10 000 cihazda hafif panel, saha verisi geçmişi, yedekleme (kapı kararı: devam, D-153). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-anlik-kanal](steps/faz-22/01-anlik-kanal.md) | bekliyor |  |
| [02-canli-konu](steps/faz-22/02-canli-konu.md) | bekliyor |  |
| [03-buyuk-filo-paneli](steps/faz-22/03-buyuk-filo-paneli.md) | bekliyor |  |
| [04-saha-verisi-gecmisi](steps/faz-22/04-saha-verisi-gecmisi.md) | bekliyor |  |
| [05-yedekleme](steps/faz-22/05-yedekleme.md) | bekliyor |  |
| [06-faz22-kapisi](steps/faz-22/06-faz22-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-21/04-olcek — tamam (f50310a)
- Ne var: examples/fleet_load.rs (N sanal cihaz, imzalı nabız, gerçek HTTP, panel yoklaması, /proc ölçümü), scripts/fleet_scale.py; düzeltmeler: liste kilit altında yalnız düz satır kopyalar (Row), `offset`/`limit`/`total`, nonce budaması saniyede bir, summary ayırmasız, kayıt yazımı 300 s'de bir, panel en çok 500 satır çizer; `Signer::from_seed`
- Sonraki adımın kullanacağı: `GET /devices?offset=&limit=` → `{devices,total}`
- Çalıştır: `python3 scripts/fleet_scale.py --devices 5000 --seconds 60`
- Ölçüm (x86 VM, 4 CPU, musl ikili, 30 s nabız, panel 5 s): p99 1000: 2,3 ms · 5000: 2,4 ms · 10000: 12,3 ms (önce 35 ms); RSS 10/40/76 MB; CPU %1,8/7,5/14; disk 16/75/141 KB/s; kart ölçülmedi
- Karar: D-151
- Açık/sorun: tam cihaz listesi 10000'de 117 ms (3,3 MB), panel sayfaları hâlâ tamamını çekiyor; tek sıçrama max 240 ms

### faz-21/05-saha-verisi — tamam (bc6e1c1)
- Ne var: manifest `[fleet] preview` (edgeslotd manifest.rs Fleet, read_preview_file; supervisor `EDGESLOT_PREVIEW` = work/.edgeslot-preview.json); modbus-reader preview.rs (10 s'de bir atomik yazım); ajan fleet.rs `previews()` (O_NOFOLLOW, 8 KiB, yalnız bildirilen anahtarlar) → nabızda `preview`; sunucu clean_preview, cihaz görünümünde `preview`; panel "Live data" kartı (birim soneki, bayat işareti); demo sayaç/sıcaklık değerleri
- Sonraki adımın kullanacağı: `GET /devices/<id>` → `preview{plugin:{values,time}}`
- Çalıştır: `cargo test -p modbus-reader --test plugin declared_preview` ve `cargo test -p edgeslot-tool --test fleet declared_preview`
- Ölçüm: yok (işlevsel, x86); results/panel/2026-12-09-dark-device-live.png
- Karar: D-152
- Açık/sorun: zincir iki testte (gerçek süpervizör+sim → dosya; ajan → sunucu), tek süreçte birleşik değil (kapıda); eski edgeslotd `[fleet]`'li manifesti reddeder; edgeslotd `sdks` testi check yükü altında bir kez 60 s zaman aşımı verdi (tek başına 2 s, yeniden check temiz)

### faz-21/06-faz21-kapisi — tamam (bu commit)
- Ne var: scripts/gate_faz21.py (metrics, restart, field, alerts, scale, units; `--keep`/`--quick`), results/2026-12-09-gate-faz21.json (6/6), demo 24 saat geri doldurur, Faz 22 adım dosyaları, faz raporu
- Sonraki adımın kullanacağı: kapı düzeni (iki gerçek kart: testee + modbus-reader/modbus-sim)
- Çalıştır: `python3 scripts/gate_faz21.py --out results/<tarih>-gate-faz21.json` (~8 dk)
- Ölçüm (x86): gerçek edgeslotd'de yeniden başlatma 3,0 s (nabız 2 s); FIRING 6,5 s, RESOLVED geri gelişten 122 s; saha değeri ilk turda (5 s yaşında); 5000 cihaz p99 2,3 ms, RSS 33 MB; edgeslot-fleet musl x86_64 2,06 MB; kart ölçülmedi
- Karar: D-153 (kapı: devam, Faz 22)
- Açık/sorun: yeni konulu eklenti edgeslotd yeniden başlatması ister (kapıda bir kez yeniden başlatıldı) → faz-22/02
