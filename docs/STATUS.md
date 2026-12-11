# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-26/04-zincirli-denetim-kaydi
**Rapor sayacı:** 3/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-11-faz-25-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM), Faz 12 (2026-12-07, x86 + aarch64 bulut VM), Faz 13 (2026-12-07, x86 + aarch64 bulut VM), Faz 14 (2026-12-07, x86 + aarch64 bulut VM), Faz 15 (2026-12-08, x86 + aarch64 bulut VM), Faz 16 (2026-12-08, x86 + aarch64 bulut VM), Faz 17 (2026-12-08, x86 + aarch64 bulut VM), Faz 18 (2026-12-08, x86), Faz 19 (2026-12-08, x86), Faz 20 (2026-12-09, x86), Faz 21 (2026-12-09, x86), Faz 22 (2026-12-10, x86), Faz 23 (2026-12-10, x86), Faz 24 (2026-12-10, x86), Faz 25 (2026-12-11, x86)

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
| 26 | Kurumsal güven: gecikme kaynağı, kurulumda sunucu anahtarı, iki kişi onayı, zincirli denetim kaydı | 5 | aktif (kapı: devam, D-179) |

## Faz 26

**Kurumsal güven: geçmiş yazımında gecikme kaynağı, kurulum satırında sunucu anahtarı (TOFU kapanışı), yayın için iki kişi onayı, zincirli denetim kaydı (kapı kararı: devam, D-179). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-gecmis-yazim-gecikmesi](steps/faz-26/01-gecmis-yazim-gecikmesi.md) | tamam | (af92349) |
| [02-kurulumda-sunucu-anahtari](steps/faz-26/02-kurulumda-sunucu-anahtari.md) | tamam | (2cf3d7e) |
| [03-iki-kisi-onayi](steps/faz-26/03-iki-kisi-onayi.md) | tamam | (bu commit) |
| [04-zincirli-denetim-kaydi](steps/faz-26/04-zincirli-denetim-kaydi.md) | bekliyor |  |
| [05-faz26-kapisi](steps/faz-26/05-faz26-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-26/01-gecmis-yazim-gecikmesi — tamam (af92349)
- Ne var: fleet history.rs `writer_priority(idle)` (SCHED_IDLE; kapanıştaki kayıt öncesi normale), `trial()` (yalnız ölçüm: `EDGESLOT_FLEET_HISTORY_TRIAL`=normal|nosync|dry); main.rs yazıcı iş parçacığı adı "history"; history_load.py `--trials`, `--runs`
- Sonraki adımın kullanacağı: yok
- Çalıştır: `python3 scripts/history_load.py --seconds 180 --trials normal`
- Ölçüm (x86, 10k cihaz, 10 s'de bir yazım, yük üreticiyle aynı 4 CPU): p99 sessiz 1,0 / normal öncelik 24,6 / SCHED_IDLE 10,9 ms; fsync'siz ve yazımsız denemelerde 17–39 ms (kaynak IO değil, CPU payı); en kötü istek 403 ms (anlık görüntü)
- Karar: D-180
- Açık: hedef "≤2× sessiz" tutmadı (kalan ≈ kilit tutma ≤9 ms; CHUNK küçültme denenmedi); ayrıcalıksız sunucu kapanışta normale dönemeyebilir; musl wrapper ENOSYS → doğrudan syscall; tool testleri /tmp/es-agent-* klasörlerini silmiyor (disk 21 GB doldu)

### faz-26/02-kurulumda-sunucu-anahtari — tamam (2cf3d7e)
- Ne var: fleet devices.rs `POST /enroll-tokens` yanıtına `server_key`; panel kayıt sayfası kurulum satırına (install.sh ve agent) `--server-key <hex>`; tools tests/fleet.rs `Env.server_key`, `round_with`
- Sonraki adımın kullanacağı: yok
- Çalıştır: `cargo test -p edgeslot-tool --test fleet the_install_line`
- Ölçüm: yok; panel Playwright ile denendi (satırdaki anahtar = server.pub, sayfa hatası 0, x86)
- Karar: yok (D-176'nın uygulaması)
- Açık: elle kurulan cihazda pin yoksa ilk temas belirler; pin kayıt jetonunu korumaz (https gerekir); anahtar döndürme yok

### faz-26/03-iki-kisi-onayi — tamam (bu commit)
- Ne var: fleet rollouts.rs `State::Proposed`, `Rollout.approved_by/approved`, `decide()` (`POST /rollouts/<id>/approve|reject`, not alanı); api.rs `require_approval` (`serve --require-approval`, `/info`); observe.rs `rollouts{state="proposed"}`; panel: "Propose rollout", Approve/Reject/Withdraw, "Awaiting approval"
- Sonraki adımın kullanacağı: olaylar `rollout.approve`, `rollout.reject` (04 zincirine girer)
- Çalıştır: `cargo test -p edgeslot-fleet --lib a_proposed_rollout`
- Ölçüm: yok; panel Playwright ile iki kullanıcıyla denendi (olga önerir, ada onaylar; sayfa hatası 0, x86)
- Karar: D-181
- Açık: yapılandırma ve eylemler için onay yok (kapsam dışı); onay bekleme süresi sınırı yok
