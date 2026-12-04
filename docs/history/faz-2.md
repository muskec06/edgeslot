# Faz 2 — eski devir notları

### faz-2/01-slot-paketi — tamam (9749df0)
- Ne var: edgeslotd/src/package.rs (`pack`, `inspect`, `extract`, `detect_arch`, `runnable_arches`), src/sha256.rs, CLI `pack/inspect/unpack`, docs/PACKAGE.md, tests/package.rs (saldırgan arşivler + bulandırma)
- Sonraki adımın kullanacağı: `Package.sums` (SHA256SUMS metni = imzalanacak içerik), `package::extract(path, dest, arch)`
- Çalıştır: `cargo test -p edgeslotd --test package`; check'te `package-4arch` (4 gerçek ikili)
- Ölçüm: VM'de (emülasyon) `unpack` armv7/aarch64'te kendi mimarisini seçti. aarch64 ikilisi 761→813 KB; VM daemon RSS ~840 KB (önce 728). Kart: ölçülmedi
- Karar: D-051
- Açık/sorun: VM'deki "okuyucu 4 KB" = eski çekirdekte VmRSS gecikmesi; smaps_rollup'a geçildi (çözüldü). Paket kodu daemon'u büyüttü → ayrı araç ikilisi 05'te değerlendirilecek

### faz-2/02-imza — tamam (0aa1595)
- Ne var: edgeslotd/src/sign.rs (`Signer`, `keygen`, `Trust::from_dir`, `verify`, `check_lines`), package.rs `SIGNATURE` üyesi, CLI `keygen`, `pack --sign`, `unpack --trust/--allow-unsigned`
- Sonraki adımın kullanacağı: `package::extract(path, dest, arch, &Trust) -> (Package, arch, imzalayan)`; doğrulama yazmadan önce
- Çalıştır: `cargo test -p edgeslotd --lib` + `--test package`; check'te `package-4arch` imzalı paketi doğrular
- Ölçüm: aarch64 ikilisi 813→850 KB (`opt_size`; özelliksiz 1047 KB). Kart: ölçülmedi
- Karar: D-052 (ed25519-compact, MIT, bağımlılıksız)
- Açık/sorun: Anahtar dağıtımı/iptali Faz 4

### faz-2/03a-atomik-kurulum — tamam (d54d44c)
- Ne var: edgeslotd/src/install.rs (`install`, `recover`, `current_dir`, `crash_point`), `manifest::discover` current bağını çözer, CLI `install --root`, `run` açılışta `recover`
- Sonraki adımın kullanacağı: `<kök>/<ad>/{current,previous}` bağları, `install::current_dir(slot)`; Loaded.file kanonik (sürüm klasörü)
- Çalıştır: `cargo test -p edgeslotd --test install` (5 adımda SIGKILL)
- Ölçüm: aarch64 ikilisi 850→866 KB. Kart: ölçülmedi
- Karar: D-053; adım 03a/03b diye bölündü (canlı değişim 03b)
- Açık/sorun: SIGKILL güç kesintisini tam taklit etmez (sayfa önbelleği); fsync sırası belgelendi

### faz-2/03b-canli-degisim — tamam (7dec8d5)
- Ne var: supervisor.rs (`replace`, `add`, `stop`, `compatible`, `sync_installed`), `manifest::load`, main döngüsü saniyede bir `sync_installed`
- Sonraki adımın kullanacağı: `Supervisor::replace(Loaded)`, `install::{CURRENT,PREVIOUS}`; reddedilen sürüm `rejected` listesinde (disk current'ı yeni sürümü gösterir, daemon eskiyi çalıştırır → 04 geri alma bunu düzeltmeli)
- Çalıştır: `cargo test -p edgeslotd --test live_update`
- Ölçüm: aarch64 ikilisi 866→874 KB. Test x86 15 sn, armv7 qemu-user 133 sn (emülasyon, debug SHA-256). Kart: ölçülmedi
- Karar: D-054
- Açık/sorun: DECISIONS 61 satır, değişmiş karar yok (arşivlenecek satır yok)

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
| [06-faz2-kapisi](steps/faz-2/06-faz2-kapisi.md) | tamam | c3f53a0 |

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

### faz-2/06-faz2-kapisi — tamam (c3f53a0)
- Ne var: crates/edgeslot-bench/src/bin/gate-faz2.rs (6 denetim; kendisi test eklentisi olarak `plugin <kip>`), scripts/gate_faz2.py, vm_run.sh VM içinde gate-faz2
- Sonraki adımın kullanacağı: gate-faz2 kalıbı ve vm_run, Faz 3 kapısı (temiz VM'de kurulum) için
- Çalıştır: `python3 scripts/gate_faz2.py [--skip-vm]` (~1 saat VM'lerle)
- Ölçüm: 5/5 geçti; daemon RSS x86_64 1044, i686 1064, armv7 VM 960, aarch64 VM 924 KB; güncelleme kesintisi x86 26–30 ms, VM 175–226 ms (emülasyon). Kart: ölçülmedi
- Karar: Faz 3 adımları sanal (D-049) yazıldı; kapı kararı kullanıcıda
