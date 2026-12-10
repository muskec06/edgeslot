# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-22/08-faz22-kapisi
**Rapor sayacı:** 3/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-09-faz-22-ara.md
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
| 22 | Anlık kanal ve büyük filo | 8 | aktif (kapı: devam, D-153) |

## Faz 22

**Anlık kanal ve büyük filo: cihaza saniyeler içinde ulaşan istekler, yeni konulu eklentinin yeniden başlatmasız kurulumu, 10 000 cihazda hafif panel, saha verisi geçmişi, yedekleme (kapı kararı: devam, D-153). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-anlik-kanal](steps/faz-22/01-anlik-kanal.md) | tamam | (7556314) |
| [02-canli-konu](steps/faz-22/02-canli-konu.md) | tamam | (68b3e8b) |
| [03-buyuk-filo-paneli](steps/faz-22/03-buyuk-filo-paneli.md) | tamam | (1354400) |
| [04-saha-verisi-gecmisi](steps/faz-22/04-saha-verisi-gecmisi.md) | tamam | (816c2ba) |
| [05-yedekleme](steps/faz-22/05-yedekleme.md) | tamam | (995aa3e) |
| [06-guvenlik-calisma-zamani](steps/faz-22/06-guvenlik-calisma-zamani.md) | tamam | (6749752) |
| [07-guvenlik-filo](steps/faz-22/07-guvenlik-filo.md) | tamam | (bu commit) |
| [08-faz22-kapisi](steps/faz-22/08-faz22-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-22/05-yedekleme — tamam (995aa3e)
- Ne var: fleet backup.rs (`create`, `restore`, `FORMAT`, `INFO`), store.rs `backup_members` (kilit altında bellekteki kayıtlar, olay günlükleri, sunucu anahtarı), `GET /api/v1/backup` (admin); CLI `admin backup -o F (--url|--data)`, `admin restore F --data DIR`; edgeslotd `package::{write_archive, read_archive}`, `lockfile::try_lock`; `serve` veri klasörünü kilitler
- Biçim: ustar + SHA256SUMS; tür başına tek `records/<kind>.json` (4096 üye sınırı yüzünden); daha yeni biçim/sürüm reddedilir; geri yükleme yalnız boş klasöre, sayılar karşılaştırılır
- Test: backup.rs iki birim testi; tests/serve.rs `a_running_server_is_backed_up_and_restored`; edgeslot-tool tests/fleet.rs `an_agent_reports_to_a_server_restored_from_a_backup` (gerçek ajan, yeniden kayıtsız imzalı nabız + imzalı config)
- Karar: D-159, D-160
- Ek düzeltme (check'i kıran `sdks` takılmasının kökü): Python SDK bekleyen sayacını atomik olmayan oku-yaz ile değiştiriyordu, C abonesinin artışı kayboluyor ve C 3600 s uyuyordu. Python artık `FUTEX_WAKE_OP` ile atomik; C ve Rust aboneleri en çok 1 s uyuyup yeniden bakıyor (ring.rs `a_miscounted_waiter_still_gets_the_record`); PROTOCOL.md güncellendi. Kötü niyetli eklenti sayacı bozarsa artık yalnız gecikme olur (06 güvenlik adımında da not edilecek)
- Açık: token CLI'ya argümanla değil `$EDGESLOT_FLEET_TOKEN` ile verilir (ps'de görünmesin)

### faz-22/06-guvenlik-calisma-zamani — tamam (6749752)
- Ne var: docs/SECURITY.md (tehdit modeli, bulgu tablosu R1–R6); bus.rs halka memfd `fchmod 0400`; supervisor.rs `ROOT_IDS`, `Slot.ids`, `give_tree`, `write_work_file`; testee `ring-reopen`, `proc-peek`; scripts/audit_deps.py
- Bulgular: R1 yüksek (abone halkayı /proc'tan yazılabilir açıyordu), R2 yüksek (kökte tüm eklentiler `nobody`: Landlock'suz kartta birbirinin aygıt fd'lerine erişim), R3 orta (iş klasöründe FIFO çalışma zamanını kilitliyordu) — üçü düzeltildi + regresyon testi; R5 düşük (serde_json 1.0.157); R6 orta kabul (kök değil + subuid yok)
- Sonraki adımın kullanacağı: SECURITY.md'ye "Audit faz-22/07" bölümü eklenir; `python3 -I scripts/audit_deps.py Cargo.lock <advisory-db>`
- Çalıştır: `cargo test -p edgeslotd --test sandbox`
- Ölçüm: yok (x86 bulut konteyneri; kartta Landlock durumu ölçülmedi)
- Karar: D-161 (D-024'ün yerine)
- Açık: `cargo audit` kurulu değil, yerine çevrimdışı RustSec eşlemesi (results/2026-12-09-dep-audit.json); eski kurulumlarda eklenti id'si değişir, iş klasörü ilk açılışta devredilir

### faz-22/07-guvenlik-filo — tamam (bu commit)
- Ne var: http.rs engellemesiz okuyucu (`serve`, `ready`, `work`, `MAX_OPEN`, `REQUEST_DEADLINE`, `MAX_BUFFERED`, `MAX_PARKED_PER_KEY`, panik → 500); store.rs `reload` (kilit altında, `RELOAD_EVERY`); alerts.rs `check_target`, `serve --allow-local-webhooks`; tests/fuzz.rs; scripts/panel_xss_check.{py,js} (check'te, Node+Playwright varsa); SECURITY.md F1–F6
- Bulgular: F1 yüksek (yavaş istemciler kimliksiz sunucuyu durduruyordu), F2 orta (bilinmeyen token her istekte diskten yükleme + iptali geri getirebilen yarış), F3 orta (webhook SSRF), F4/F5 düşük — düzeltildi + test; F6 düşük kabul (giriş sınırı hesap başına değil)
- Sonraki adımın kullanacağı: kapı güvenlik regresyonları: `cargo test -p edgeslot-fleet --test fuzz`, `python3 scripts/panel_xss_check.py`, `cargo test -p edgeslotd --test sandbox`
- Çalıştır: `python3 scripts/panel_xss_check.py`
- Ölçüm: 4 yavaş istemci/2 işçi normal istek 29 s → 50 yavaş istemciyle 0.0 s; 10 000 cihaz nabız p99 2.0 ms (x86, results/2026-12-10-fleet-slowloris.json)
- Karar: D-162, D-163
- Açık: DNS rebinding (kontrol ile bağlantı arası) artık risk olarak yazıldı; kapı 20/21 betiklerine `--allow-local-webhooks` eklendi
