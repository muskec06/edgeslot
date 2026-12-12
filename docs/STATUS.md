# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-29/03b-kapsamli-rol-panel
**Rapor sayacı:** 3/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-12-faz-28-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM), Faz 12 (2026-12-07, x86 + aarch64 bulut VM), Faz 13 (2026-12-07, x86 + aarch64 bulut VM), Faz 14 (2026-12-07, x86 + aarch64 bulut VM), Faz 15 (2026-12-08, x86 + aarch64 bulut VM), Faz 16 (2026-12-08, x86 + aarch64 bulut VM), Faz 17 (2026-12-08, x86 + aarch64 bulut VM), Faz 18 (2026-12-08, x86), Faz 19 (2026-12-08, x86), Faz 20 (2026-12-09, x86), Faz 21 (2026-12-09, x86), Faz 22 (2026-12-10, x86), Faz 23 (2026-12-10, x86), Faz 24 (2026-12-10, x86), Faz 25 (2026-12-11, x86), Faz 26 (2026-12-11, x86), Faz 27 (2026-12-12, x86), Faz 28 (2026-12-12, x86)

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
| 29 | Kurumsal işletme: akışla yedek, kilit kök nedeni, etiket kapsamlı roller, denetim raporu | 6 | aktif (kapı: devam, D-192) |

## Faz 29

**Kurumsal işletme: yedeğin akışla alınması, agent kilidi kararsızlığının kök nedeni, etiket kapsamlı roller (saha ekibi yalnız kendi cihazları), denetim raporu (kapı kararı: devam, D-192). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-yedek-akisi](steps/faz-29/01-yedek-akisi.md) | tamam | (409c040) |
| [02-kilit-kok-nedeni](steps/faz-29/02-kilit-kok-nedeni.md) | tamam | (22af077) |
| [03a-kapsamli-rol-sunucu](steps/faz-29/03a-kapsamli-rol-sunucu.md) | tamam | (bu commit) |
| [03b-kapsamli-rol-panel](steps/faz-29/03b-kapsamli-rol-panel.md) | bekliyor |  |
| [04-denetim-raporu](steps/faz-29/04-denetim-raporu.md) | bekliyor |  |
| [05-faz29-kapisi](steps/faz-29/05-faz29-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-29/01-yedek-akisi — tamam (409c040)
- Ne var: fleet store.rs `backup_spool` (`Spooled`), backup.rs `create` (ara dosya, `history: Option<(&mut dyn Read, u64)>`), history.rs `history_file`/`encode_snapshot`, http.rs `Response::file`/`body_bytes` (`park` kutulandı); edgeslotd package.rs `write_archive_with`, `Streamed`; history_load.py `--runs quiet,backup`, `--server`
- Sonraki adımın kullanacağı: edgeslotd lockfile.rs, tool `agent` kolu
- Çalıştır: `python3 scripts/history_load.py --runs quiet,backup`
- Ölçüm (x86, 10k + 10k, 30 s'de bir 310 MB yedek): RSS tepesi 562 / 551 MB (+12 MB; önce 1,32 GB, +772 MB); p99 3,1 / 2,3 ms; en uzun yanıt 141 ms (önce 123)
- Karar: D-193
- Açık: kayıtlar kilit altında ara dosyaya yazılıyor (~100 MB, en uzun yanıt 141 ms); `admin backup --data` geçmişi belleğe okuyor

### faz-29/02-kilit-kok-nedeni — tamam (22af077)
- Ne var: edgeslotd lockfile.rs `try_lock` → `Held` (POSIX kayıt kilidi `fcntl_lock`, aynı süreç için yol tablosu `HELD`); fleet observe.rs `Lock` `Held` tutar; tool testinden yeniden deneme kalktı
- Neden: flock açık dosyaya bağlı; başka iş parçacığının fork'ladığı çocuk exec'e kadar kilidi paylaşıyordu
- Sonraki adımın kullanacağı: users.rs `Caller`, `required`; devices.rs, rollouts.rs, configs.rs, actions.rs seçicileri
- Çalıştır: `cargo test -p edgeslotd --lib lockfile`
- Ölçüm (x86): önce bırakılan kilit 6000 denemede 806–2428 kez meşgul; şimdi 0; tests/fleet.rs 200/200 yeniden denemesiz (`results/2026-12-12-agent-lock-200.json`)
- Karar: D-194 (D-176'nın kilit türü)
- Açık: kilit dosyası süreç içinde başka yerde açılıp kapanırsa kilit düşer (belgelendi; açan yok)

### faz-29/03a-kapsamli-rol-sunucu — tamam (bu commit)
- Ne var: fleet scope.rs (`Scope`, `covers`, `App::scope_gate`, `scope_filter`); `Token.scope`, `User.scope`, `Caller.scope`; devices.rs `list_in`, `summary_in`; API `scope` (tokens, users POST/PATCH), CLI `--scope`; `/info` `scope`
- Sonraki adımın kullanacağı: `scope_gate` (kapalı yolları burada açmak), `covers`, web/app.js
- Çalıştır: `cargo test -p edgeslot-fleet --lib scope::`
- Ölçüm: yok (gerçek HTTP elle, demo 6: kapsamlı operatör 2/6 cihaz, başka saha 404, tüm filoya yayın 403; x86)
- Karar: D-195; adım 03a/03b diye bölündü
- Açık: olaylar, uyarılar, gruplar, geçmiş, bakım pencereleri ve panel kapsamlı kullanıcıya kapalı (403) → 03b
