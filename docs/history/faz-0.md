# Faz 0 — eski devir notları

### faz-0/01-iskelet — tamam (9018444)
- Ne var: Cargo workspace (crates/edgeslotd, edgeslot-proto `PROTOCOL_VERSION`, edgeslot-sdk, edgeslot-bench, examples/hello-plugin); scripts/setup.sh, scripts/check.sh; .github/workflows/check.yml; .cargo/config.toml (rust-lld); LICENSE.
- Sonraki adımın kullanacağı: `edgeslot-proto` (manifest tipleri buraya ya da edgeslotd'ye), workspace lint `unsafe_code = "deny"` (fd/mmap sınırında modül bazında `allow` + gerekçe).
- Çalıştır: `bash scripts/setup.sh && bash scripts/check.sh`
- Ölçüm: aarch64 edgeslotd statik ikili 338 888 bayt (bulut x86 üzerinde derlenmiş; kartta çalışma ölçülmedi). qemu-aarch64/qemu-arm `--version` duman testi geçti.
- Karar: D-008 (rust-lld ile çapraz bağlama), D-009 (qemu duman testi check'te).
- Açık/sorun: yok (GitHub Actions check yeşil).

### faz-0/02-manifest — tamam (5155c5c)
- Ne var: crates/edgeslotd/src/manifest.rs (`Manifest`, `parse`, `validate`, `validate_set`, `check_dir`, `summary`), src/lib.rs, `edgeslotd check <klasör>`; examples/slots/{counter,doubler,printer}; tests/check_cli.rs + fixtures.
- Sonraki adımın kullanacağı: `manifest::check_dir(&Path) -> Report { loaded: Vec<Loaded>, errors, warnings }`, `Loaded::exec_path()`, `Manifest.args`, `Manifest.limits`.
- Çalıştır: `cargo run -p edgeslotd -- check examples/slots`
- Ölçüm: aarch64 edgeslotd 570 760 bayt (serde+toml ile; x86'da çapraz derleme).
- Karar: D-010 (serde+toml), D-011 (konu başına tek yayıncı), D-012 (manifest yeri ve exec çözümü).
- Açık/sorun: Eksik `exec` yalnızca uyarı (örnek eklentiler 03/04'te yazılacak).

### faz-0/03-surec-yoneticisi — tamam (04e7971)
- Ne var: edgeslotd/src/supervisor.rs (`Supervisor::{new,start_all,tick,status,shutdown}`, `ChildSetup` pre_exec), limits.rs (cgroup v2 / RLIMIT_DATA), logfile.rs (`RotatingLog`), `edgeslotd run <klasör> [--state-dir]`, src/bin/edgeslot-testee.rs (test eklentisi), tests/supervisor.rs.
- Sonraki adımın kullanacağı: `spawn_plugin`/`ChildSetup` — 04/05 burada eklentiye soket ve fd geçirecek (pre_exec'te dup2); `Supervisor::tick` ana döngü (50 ms).
- Çalıştır: `cargo test -p edgeslotd --test supervisor`
- Ölçüm: aarch64 edgeslotd 665 400 bayt (x86'da çapraz derleme).
- Karar: D-013…D-016.
- Açık/sorun: cgroup v2 yolu bu bulutta (v1 hibrit) test edilemedi; testler RLIMIT_DATA yolunu sınar → Faz 1'de kartta doğrulanacak (Pi OS'ta bellek denetleyicisi varsayılan kapalı olabilir). Daemon SIGKILL ile ölürse eklentinin alt süreçleri (torunlar) kalabilir; yalnız cgroup.kill ile çözülür.

### faz-0/04-veri-yolu — tamam (734ac14)
- Ne var: edgeslot-proto (msg.rs `Msg` kodlama, wire.rs `send/recv` + SCM_RIGHTS, layout.rs halka düzeni); edgeslot-sdk (`Client::from_env`, `Publisher::send/send_with`, `Subscriber::recv/try_recv/recv_timeout/lost`, map.rs tek unsafe modül); edgeslotd bus.rs (`Bus`, `Topic::create`), control.rs (`serve`, `Grants`); edgeslot-bench.
- Sonraki adımın kullanacağı: `control::serve` (05'te aygıt isteği mesajı buraya), `wire::send(.., fds)`, `ChildSetup` (pre_exec).
- Çalıştır: `cargo run -p edgeslot-bench --release -- --quick`
- Ölçüm: x86 bulut (4 vCPU Xeon 2.1 GHz), 1 KB: p50 41.6 µs, p99 178 µs, max 3.2 ms (20 000 mesaj, 200 µs aralık, kayıp 0); akış 1 528 MB/s, %9.9 kayıp (yazar okurdan hızlı). Kartta ölçülmedi.
- Karar: D-017…D-020 (futex, salt-okunur halka, SEQPACKET + fd env, kopya modeli).
- Açık/sorun: Rapor: docs/reports/2026-12-03-faz-0-ara.md.

## Faz 0

**Faz 0 tümüyle x86 Linux'ta ve sahte aygıtlarla yürür; gerçek kart Faz 1'de gerekir (CLAUDE.md "Donanım kuralı").**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-iskelet](steps/faz-0/01-iskelet.md) | tamam | 9018444 |
| [02-manifest](steps/faz-0/02-manifest.md) | tamam | 5155c5c |
| [03-surec-yoneticisi](steps/faz-0/03-surec-yoneticisi.md) | tamam | 04e7971 |
| [04-veri-yolu](steps/faz-0/04-veri-yolu.md) | tamam | 734ac14 |
| [05-yetki-fd](steps/faz-0/05-yetki-fd.md) | tamam | df4c239 |
| [06-ayak-izi](steps/faz-0/06-ayak-izi.md) | tamam | d3c4393 |
| [07-faz0-kapisi](steps/faz-0/07-faz0-kapisi.md) | tamam | a87c120 |

Kapı: geçti (D-028). Faz raporu: docs/reports/2026-12-03-faz-0-faz-sonu.md

### faz-0/05-yetki-fd — tamam (df4c239)
- Ne var: edgeslotd/src/devices.rs (`DeviceProvider`, `KernelDevices`, `FakeDevices`, `open_all`, gpio_cdev), supervisor.rs (`private_dev`, `probe_mount_namespace`, `RunAs`, `Isolation`, `Supervisor::with_devices`), proto `Msg::Device` + fake.rs; SDK devices.rs (`Serial`, `I2c`, `Gpio`, `Client::{serial,i2c,gpio}`), sys.rs (ioctl'ler); tests/devices.rs.
- Sonraki adımın kullanacağı: `Supervisor::isolation()`, `Config { hide_dev, run_as }`; 06 bellek ölçümünde eklenti başına ek maliyet (ctl + log iş parçacığı, 64 KB yığın).
- Çalıştır: `cargo test -p edgeslotd --test devices` (root ile tam; root değilse ret testi SKIP)
- Ölçüm: aarch64 edgeslotd 699 600 bayt.
- Karar: D-021…D-025 (fd ile aygıt, I2C veri yolu düzeyi, mount ad alanı, nobody, gpio-cdev v2).
- Açık/sorun: Gerçek I2C/GPIO arka ucu bulutta denenemedi (aygıt yok) → Faz 1 kartta. CI'da ret testi `sudo` adımıyla koşar; ilk CI sonucunda doğrulanacak.

### faz-0/06-ayak-izi — tamam (d3c4393, CI düzeltmeleri 8261244, 87dc744)
- Ne var: edgeslot-bench footprint.rs (gerçek daemon + N boşta `hello-plugin --idle`: RSS/PSS, açılış, boşta CPU), `--quick` eşikleri check.sh'te (D-026), `--out`; scripts/size_matrix.sh; docs/OLCUM.md (yöntem + Docker karşılaştırma yöntemi); README ölçüm tablosu; results/2026-12-03-x86-faz0.json.
- Sonraki adımın kullanacağı: `target/release/edgeslot-bench [--quick] --out <json>`; kapı betiği bu JSON'u okuyabilir.
- Çalıştır: `cargo run -p edgeslot-bench --release -- --out results/<tarih>-<ad>.json`
- Ölçüm (x86 bulut VM, kart DEĞİL): boşta daemon RSS 2.6 MB (1 eklenti) / 3.0 MB (10) / 4.1 MB (50), eklenti başına +32 KB; açılış 5/12/116 ms; gecikme p50 38 µs, p99 143 µs; aarch64 ikili 700 KB (cargo varsayılanı 5.7 MB).
- Karar: D-026, D-027.
- Açık/sorun: CI'da iki gerçek hata yakalandı ve düzeltildi: miras CLOEXEC'siz fd'lerin eklentiye sızması; nobody'nin ikiliye erişememesi (yol izinleri — kurulumda dikkat). Kartta ölçüm Faz 1.

### faz-0/07-faz0-kapisi — tamam (a87c120)
- Ne var: examples/chain/{sensor,filter,logger} + slots/; scripts/gate_faz0.py (6 denetim, root gerekir); scripts/board_run.sh (`faz0`); faz raporu docs/reports/2026-12-03-faz-0-faz-sonu.md; results/2026-12-03-x86-gate-faz0.json.
- Sonraki adımın kullanacağı: `bash scripts/board_run.sh faz0` (kartta bench + kapı).
- Çalıştır: `sudo python3 scripts/gate_faz0.py`
- Ölçüm: kapı x86 bulutta 5/5 koşu yeşil; zincirle boşta daemon RSS 2 960 KB (x86, kart değil).
- Karar: D-028 devam, D-029 BeagleBone (armv7), D-030 Modbus; Faz 1 adım dosyaları BeagleBone'a göre güncellendi (kartta derleme yok, Landlock eksik olabilir, Docker bellek baskısı).


