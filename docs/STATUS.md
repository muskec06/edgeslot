# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-27/03-onay-kapsami
**Rapor sayacı:** 2/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-11-faz-26-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM), Faz 12 (2026-12-07, x86 + aarch64 bulut VM), Faz 13 (2026-12-07, x86 + aarch64 bulut VM), Faz 14 (2026-12-07, x86 + aarch64 bulut VM), Faz 15 (2026-12-08, x86 + aarch64 bulut VM), Faz 16 (2026-12-08, x86 + aarch64 bulut VM), Faz 17 (2026-12-08, x86 + aarch64 bulut VM), Faz 18 (2026-12-08, x86), Faz 19 (2026-12-08, x86), Faz 20 (2026-12-09, x86), Faz 21 (2026-12-09, x86), Faz 22 (2026-12-10, x86), Faz 23 (2026-12-10, x86), Faz 24 (2026-12-10, x86), Faz 25 (2026-12-11, x86), Faz 26 (2026-12-11, x86)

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
| 27 | Güvenin kalıntıları: kısa kilit, test klasörleri, onay kapsamı, zincir sabitleme | 5 | aktif (kapı: devam, D-183) |

## Faz 27

**Güvenin kalıntıları: geçmiş kodlamasında daha kısa kilit, testlerin geçici klasörleri, onayın yapılandırma ve toplu eylemlere yayılması, denetim zincirini dışarıda sabitleme (kapı kararı: devam, D-183). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kilit-parcalari](steps/faz-27/01-kilit-parcalari.md) | tamam | (f395593) |
| [02-test-gecici-klasorleri](steps/faz-27/02-test-gecici-klasorleri.md) | tamam | (bu commit) |
| [03-onay-kapsami](steps/faz-27/03-onay-kapsami.md) | bekliyor |  |
| [04-zincir-sabitleme](steps/faz-27/04-zincir-sabitleme.md) | bekliyor |  |
| [05-faz27-kapisi](steps/faz-27/05-faz27-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-26/05-faz26-kapisi — tamam (e6a42a3)
- Ne var: scripts/gate_faz26.py (yük: idle < normal aynı koşuda; musl'de history iş parçacığı SCHED_IDLE; anahtarlı kurulum; gerçek HTTP'de onay; imzalı dışa aktarım + `edgeslot verify-events` dört bozma; faz 24/25 kontrolleri; birim; boyut); results/2026-12-11-gate-faz26.json; Faz 27 adım dosyaları
- Sonraki adımın kullanacağı: scripts/history_load.py `--trials`, examples/history_size.rs (faz-27/01)
- Çalıştır: `python3 scripts/gate_faz26.py --quick`
- Ölçüm (x86): 12/12; nabız p99 sessiz 1,5 / normal 15,9 / idle 10,6 ms; kilit ≤8 ms
- Karar: D-183
- Açık: normal–idle farkı koşudan koşuya değişiyor (24,6→15,9 ms normal)

### faz-27/01-kilit-parcalari — tamam (f395593)
- Ne var: fleet history.rs `CHUNK` 256 → 32; metrics.rs `encode` kilit altında yalnız parçanın kopyası (`Series`/`Field`/`Ring` Clone), kodlama kilit dışında; examples/history_size.rs `by_chunk` (parça boyutuna göre kilit ve süre)
- Sonraki adımın kullanacağı: yok
- Çalıştır: `python3 scripts/history_load.py --seconds 180 --trials normal`
- Ölçüm (x86, 10k cihaz, 10 s'de bir yazım, aynı koşu): p99 sessiz 1,43 / idle 1,75 / normal 1,42 ms (önce 10,6 ms); en kötü 42 ms (önce 373); kilit tutma 0,24 ms (yalıtık); kodlama ~%30 uzun
- Karar: yok
- Açık: anlık görüntü sırasında bellek tepesi ~2 × 294 MB (örneklemede 1,13 GB, bitişte 567 MB; yeni değil, artık görülüyor); varsayılan 300 s ayrı ölçülmedi

### faz-27/02-test-gecici-klasorleri — tamam (bu commit)
- Ne var: scripts/check.sh 2 saattir dokunulmamış `/tmp/es.????` (eski başarısız koşuların klasörleri) silinir, tutulanın boyutu yazılır; scripts/gate_faz23.py `cargo_tests` ayrı TMPDIR'da koşar ve siler (tüm kapılar bunu kullanır)
- Sonraki adımın kullanacağı: yok
- Çalıştır: `bash scripts/check.sh` (son satırlarda "info tmp: ...")
- Ölçüm: elle `cargo test --workspace` 108 klasör / 219 MB bırakıyor; 15 başarısız check klasörü 5,3 GB'tı; kapı yolu artık 0 bırakıyor (x86)
- Karar: D-184 (adım dosyasındaki "Drop'lu yardımcı" yerine)
- Açık: elle `cargo test` hâlâ /tmp'ye yazar (`TMPDIR=$(mktemp -d) cargo test` önerilir)
