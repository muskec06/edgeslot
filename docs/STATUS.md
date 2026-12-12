# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-28/02-toplu-eylem
**Rapor sayacı:** 1/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-12-faz-27-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM), Faz 12 (2026-12-07, x86 + aarch64 bulut VM), Faz 13 (2026-12-07, x86 + aarch64 bulut VM), Faz 14 (2026-12-07, x86 + aarch64 bulut VM), Faz 15 (2026-12-08, x86 + aarch64 bulut VM), Faz 16 (2026-12-08, x86 + aarch64 bulut VM), Faz 17 (2026-12-08, x86 + aarch64 bulut VM), Faz 18 (2026-12-08, x86), Faz 19 (2026-12-08, x86), Faz 20 (2026-12-09, x86), Faz 21 (2026-12-09, x86), Faz 22 (2026-12-10, x86), Faz 23 (2026-12-10, x86), Faz 24 (2026-12-10, x86), Faz 25 (2026-12-11, x86), Faz 26 (2026-12-11, x86), Faz 27 (2026-12-12, x86)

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
| 28 | Ölçek ve onay akışı: akışla anlık görüntü, onaylı toplu eylem, onay bildirimi, denetim görünürlüğü | 5 | aktif (kapı: devam, D-187) |

## Faz 28

**Ölçek ve onay akışı: geçmiş anlık görüntüsünün akışla yazılması, onaylı toplu eylem, bekleyen onay bildirimi, denetim izinin panelde görünmesi (kapı kararı: devam, D-187). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-anlik-goruntu-akisi](steps/faz-28/01-anlik-goruntu-akisi.md) | tamam | (bu commit) |
| [02-toplu-eylem](steps/faz-28/02-toplu-eylem.md) | bekliyor |  |
| [03-onay-bildirimi](steps/faz-28/03-onay-bildirimi.md) | bekliyor |  |
| [04-denetim-gorunumu](steps/faz-28/04-denetim-gorunumu.md) | bekliyor |  |
| [05-faz28-kapisi](steps/faz-28/05-faz28-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-27/04-zincir-sabitleme — tamam (25ed92a)
- Ne var: fleet anchor.rs (`App::anchor_tick`, `Anchors`), store.rs `event_head()` (satır sayısı bellekte, dönüşümde düşülür); `serve --audit-anchor-every <s> --audit-anchor-url <webhook>`; edgeslot-tool audit.rs `check_anchor` → `Anchored::{Found, RotatedOut}`; `verify-events --anchor <dosya>...`
- Sonraki adımın kullanacağı: stdout'taki `{"anchor":...}` satırı; kapı için gerçek HTTP dışa aktarım + yeniden yazım
- Çalıştır: `edgeslot verify-events export.jsonl --server-key <hex> --anchor a.json`
- Ölçüm: yok (uçtan uca elle: stdout + yerel webhook özeti aldı, x86)
- Karar: D-186
- Açık: dönüşümle düşen satırlar denetlenmez; zamanları kaydıran yeniden yazım en yeni başla yakalanır

### faz-27/05-faz27-kapisi — tamam (77c615e)
- Ne var: scripts/gate_faz27.py (yük ≤2× sessiz; `/tmp` temizliği; gerçek HTTP'de yapılandırma onayı; sabitleme: stdout + webhook, `--anchor` ile diskte yeniden yazım yakalanır; Faz 26/24 kontrolleri; birim; boyut); results/2026-12-12-gate-faz27.json; Faz 28 adım dosyaları
- Sonraki adımın kullanacağı: scripts/history_load.py, examples/history_size.rs, history.rs `snapshot`/`seal`
- Çalıştır: `python3 scripts/gate_faz27.py --quick`
- Ölçüm (x86): 11/11; nabız p99 sessiz 1,80 / yazarken 1,92 ms; kilit ≤1 ms
- Karar: D-187
- Açık: toplu eylem yolu yok (faz-28/02)

### faz-28/01-anlik-goruntu-akisi — tamam (bu commit)
- Ne var: fleet history.rs `write_snapshot` (geçici dosyaya akışla, sağlama yolda, uzunluk sonda başlığa); metrics.rs `encode_to(.., spill_at, out)` + `SPILL` (1 MiB); sayılar baştaki listeden, giden cihaz boş yazılır; history_load.py `rss_write_extra_kb`
- Sonraki adımın kullanacağı: approval.rs (`may`), actions.rs
- Çalıştır: `python3 scripts/history_load.py --devices 10000 --history 10000 --seconds 180`
- Ölçüm (x86, 10k, aynı koşu): yazarken RSS tepesi 569 MB = bitiş (önce 1,13 GB); yazımsız koşudan +19 MB; 294 MB anlık görüntü 3,0 s (önce 2,4 s); p99 1,62 / sessiz 1,48 ms
- Karar: D-188
- Açık: yedek (`history_bytes`) hâlâ bellekte kuruyor; kararsız `a_second_agent_on_the_same_cache_refuses_to_start` (fork–exec arası paylaşılan flock) yeniden denemeyle düzeltildi
