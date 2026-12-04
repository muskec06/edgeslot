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
