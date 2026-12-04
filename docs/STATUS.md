# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-2/06-faz2-kapisi
**Rapor sayacı:** 2/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-04-faz-2-ara-1.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049)

## Fazlar

| Faz | Ad | Adım | Durum |
| --- | --- | --- | --- |
| 0 | Çekirdek kanıtı | 7 | tamam |
| 1 | Gerçek kart, gerçek protokol | 11 | tamam (sanal; kart ölçülmedi) |
| 2 | Paket ve güncelleme | 7 | aktif |
| 3 | Yayın | — | bekliyor |
| 4 | Filo yönetimi | — | bekliyor |

## Faz 2

**Kart yok, tüm testler sanal (D-049): x86_64, i686 yerel; armv7/aarch64 qemu-system VM.**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-slot-paketi](steps/faz-2/01-slot-paketi.md) | tamam | 9749df0 |
| [02-imza](steps/faz-2/02-imza.md) | tamam | 0aa1595 |
| [03a-atomik-kurulum](steps/faz-2/03a-atomik-kurulum.md) | tamam | d54d44c |
| [03b-canli-degisim](steps/faz-2/03b-canli-degisim.md) | tamam | 7dec8d5 |
| [04-geri-alma](steps/faz-2/04-geri-alma.md) | tamam | 785b640 |
| [05-calisma-zamani-guncelleme](steps/faz-2/05-calisma-zamani-guncelleme.md) | tamam | 188d71e |
| [06-faz2-kapisi](steps/faz-2/06-faz2-kapisi.md) | bekliyor | |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Yok (Faz 1 kapısı: Devam, D-050).
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-2/04-geri-alma — tamam (785b640)
- Ne var: supervisor.rs (`Trial`, `check_trials`, `back_to`), manifest `[health] ready_seconds/stable_seconds`, control `Grants.ready` (Hello), install.rs (`rollback`, `write_status` → `<slot>/update.json`), testee `ready` kipi
- Sonraki adımın kullanacağı: deneme/geri alma kalıbı (yeni sürüm → sağlık → eskiye dön) çalışma zamanının kendi güncellemesi için
- Çalıştır: `cargo test -p edgeslotd --test rollback` (açılışta çöken, Hello'suz, geç çöken → geri; iyi → kalır; canlı uygulanamayan → current geri)
- Ölçüm: armv7 qemu-system VM 512 MB (emülasyon): tüm testler + gate-faz1 geçti, daemon RSS 896 KB (results/2026-12-04-qemu-system-armv7-vm-faz2-04.json). aarch64 ikilisi 885 KB. Kart: ölçülmedi
- Karar: D-055; 03b'nin açığı (disk/daemon ayrışması) kapandı
- Açık/sorun: Deneme yalnız bellekte (daemon deneme sırasında yeniden başlarsa yeni sürüm kalır)

### faz-2/05-calisma-zamani-guncelleme — tamam (188d71e)
- Ne var: edgeslotd/src/selfupdate.rs (`Runtime::start/poll/exec_failed`, `preflight`), `run --runtime-root`, `exec_runtime` (execve, aynı pid), packaging/edgeslotd.service, test kancası `EDGESLOT_TEST_ABORT_AFTER_MS`
- Sonraki adımın kullanacağı: kapıda aynı akış (bozuk → ret, iyi → exec + deneme, denemede ölen → previous)
- Çalıştır: `cargo test -p edgeslotd --test runtime_update`
- Ölçüm: eklenti kesintisi (eski eklenti sürecinin bitişi → yenisinin başlaması) x86 debug 27–34 ms; armv7 qemu-system VM 303 ms (emülasyon; results/2026-12-04-qemu-system-armv7-vm-faz2-05.json). aarch64 ikilisi 900 KB. Kart: ölçülmedi
- Karar: D-056 (eklenti fd devri yok; tek ikili korunur)
- Açık/sorun: Ön sınamayı geçip exec'ten hemen sonra ölen sürüm yalnız servis yöneticisi (Restart=always) varsa geri alınır
