# Faz 1 — eski devir notları

### faz-1/01a-emulator-kosusu — tamam (313967d)
- Ne var: scripts/emu_gate.sh (binfmt kaydı + armv7 derleme + kapı), gate_faz0.py `--prebuilt/--machine/--no-memory`, check.sh `test-armv7-qemu` aşaması (tüm testler armv7 olarak; CI'da da), results/2026-12-03-qemu-armv7-gate.json.
- Sonraki adımın kullanacağı: `sudo bash scripts/emu_gate.sh`; 01b'de karta aynı armv7 ikilileri (`target/armv7-unknown-linux-musleabihf/release`) + `gate_faz0.py --prebuilt`.
- Çalıştır: `sudo bash scripts/emu_gate.sh --out results/<tarih>-qemu-armv7-gate.json`
- Ölçüm: yok (emülatör; bellek "ölçülmedi"). Kapı 5/5 işlev denetimi armv7'de geçti (3 koşu).
- Karar: D-031 (01 bölündü; 01b kart gelene dek ertelendi).
- Açık/sorun: qemu-user RLIMIT_DATA'yı uygulamıyor ve /proc/self/fd'yi farklı gösteriyor → iki test emülatörde SKIP. Çekirdek özellikleri (mount ad alanı, open_tree) ana makine çekirdeğinden geldi; BeagleBone çekirdeğinde 01b doğrulayacak.

### faz-1/02-modbus-eklentisi — tamam (1ac2174)
- Ne var: plugins/modbus-reader (frame: CRC/RTU/MBAP, transport: `Rtu`, `Tcp`, `Transport::read`; sim: `Sim::serve_rtu/serve_tcp`; bin modbus-sim); bus.rs `Topic::subscriber()`, `Supervisor::bus()`
- Sonraki adımın kullanacağı: `meter/values` 24 B `record::Value::decode`, `<konu>/stats` 32 B `record::Stats` (D-032)
- Çalıştır: `cargo test -p modbus-reader` (uçtan uca: pty RTU + loopback TCP, gerçek supervisor)
- Ölçüm: yok (işlevsel adım)
- Karar: D-032 (args ile yapılandırma, kayıt biçimi), D-033 (yalnız FC3/4, yeniden deneme kuralı)
- Açık/sorun: nokta başına ayrı istek (toplu okuma yok); `net = "local"` henüz uygulanmıyor (04'te)

### faz-1/03-mqtt-koprusu — tamam (0c4f160)
- Ne var: plugins/mqtt-bridge (mqtt: asgari 3.1.1 QoS1; outbox: `Outbox`, `Spool`; format: `--json` alanları; broker: test aracı); `needs.connect` + `Client::connect` (protokol v3, control.rs `connect`); `Topic::publisher()`; exec yolu mutlak (göreli klasör hatası düzeltildi)
- Sonraki adımın kullanacağı: ağ = `needs.connect` üzerinden fd (D-034); 04'te eklenti ağ ad alanı kapalı olabilir
- Çalıştır: `cargo test -p mqtt-bridge`; örnek: examples/modbus-mqtt (modbus-sim + mosquitto)
- Ölçüm: kesinti testi 1200 kayıt, kayıp 0, sıra korunur (x86); aarch64 edgeslotd 701→737 KB (connect/çözümleyici)
- Karar: D-034, D-035 (TLS yok), D-036 (bellek→disk tampon)
- Açık/sorun: TLS yok; köprü çökerse bellek kuyruğu kaybolur (disk kısmı kalır); mosquitto testi yalnız kuruluysa koşar (CI kurar)



### faz-1/04-kisit-katmani — tamam (059ad5e)
- Ne var: edgeslotd/src/sandbox.rs (`probe`, `landlock_ruleset`, `seccomp_filter`, `Prepared::apply`), supervisor.rs (`sandbox_for`, `probe_net_namespace`, `features_json`), manifest `strict`, `needs.read/write`; tests/sandbox.rs; `edgeslotd features`
- Sonraki adımın kullanacağı: eklenti varsayılanı ağsız + yalnız iş dizini (TMPDIR); C/Python SDK örnekleri buna uymalı (yorumlayıcı /usr altında, okunur)
- Çalıştır: `cargo test -p edgeslotd --test sandbox`; kart: `bash scripts/board_run.sh sandbox`
- Ölçüm: x86 bulut: Landlock ABI 7, seccomp var; qemu-user'da ikisi de yok (testler SKIP). Kart: ölçülmedi
- Karar: D-038…D-041
- Açık/sorun: `net="local"` = open; kart çekirdeği (5.10?) Landlock'suz olabilir → zayıf kip; aarch64 ikili 737→759 KB

### faz-1/05-c-ve-python-sdk — tamam (8ba947b)
- Ne var: sdk/c/edgeslot.h (`es_init`, `es_publish/subscribe`, `es_send/recv`, `es_device_fd`, `es_connect`), sdk/python/edgeslot.py (`Client`, `Topic.send/recv`), examples/c/counter.c, examples/python/counter.py, docs/PROTOCOL.md (64 satır); tests/sdks.rs
- Sonraki adımın kullanacağı: C eklentisi `cc -I sdk/c`; Python dosyaları eklenti klasöründe olmalı (Landlock)
- Çalıştır: `cargo test -p edgeslotd --test sdks` (cc/python3 yoksa SKIP)
- Ölçüm: 1500 kayıt @2 kHz, üç yönde boşluk 0, kayıp 0 (x86)
- Karar: D-042, D-043
- Açık/sorun: Python bekleyen sayacı atomik değil (en çok 50 ms gecikme); C SDK armv7'de derlenmedi (kartta/çapraz C derleyicisi yok)

### faz-1/06-docker-karsilastirma — yarım (0106bff)
- Ne var: crates/edgeslot-bench/src/bin/chain-stage.rs (src/filter/sink; veri yolu ya da Unix soketi), scripts/docker_compare.py, board_run.sh `docker-karsilastirma`, README tablosu
- Çalıştır: `sudo python3 scripts/docker_compare.py` (docker gerekli)
- Ölçüm: x86 bulut (kart değil): bellek 2.3 vs 200 MB RSS (dockerd+containerd tek başına 168 MB), ilk kayda 8 vs 473 ms, p99 357 vs 430 µs, disk 1.3 vs 235 MB
- Karar: D-044
- Kalan: BeagleBone'da koşu (armv7 statik ikililer + docker.io) ve README'ye kart sütunu

## Faz 1

**Kart: BeagleBone (armv7, D-029) — şimdilik yok, kanıt kartsız toplanıyor (D-045). [KART] adımlarında oturum kurulumu hazırlar, push eder ve durur; koşuyu kullanıcı yapar.**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01a-emulator-kosusu](steps/faz-1/01a-emulator-kosusu.md) | tamam | 313967d |
| [01b-kart-kurulumu](steps/faz-1/01b-kart-kurulumu.md) | ertelendi (kart yok) | |
| [02-modbus-eklentisi](steps/faz-1/02-modbus-eklentisi.md) | tamam | 1ac2174 |
| [03-mqtt-koprusu](steps/faz-1/03-mqtt-koprusu.md) | tamam | 0c4f160 |
| [04-kisit-katmani](steps/faz-1/04-kisit-katmani.md) | tamam | 059ad5e |
| [05-c-ve-python-sdk](steps/faz-1/05-c-ve-python-sdk.md) | tamam | 8ba947b |
| [06-docker-karsilastirma](steps/faz-1/06-docker-karsilastirma.md) | ertelendi (x86 tamam, kart yok) | 0106bff |
| [06b-cok-mimari-ve-vm](steps/faz-1/06b-cok-mimari-ve-vm.md) | tamam | d86fc14 |
| [06c-kisitli-kaynak](steps/faz-1/06c-kisitli-kaynak.md) | tamam | 89d6042 |
| [06d-dayaniklilik](steps/faz-1/06d-dayaniklilik.md) | tamam | 4078450 |
| [07-faz1-kapisi](steps/faz-1/07-faz1-kapisi.md) | tamam | 767ad16 |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

### faz-1/06b-cok-mimari-ve-vm — tamam (d86fc14)
- Ne var: sandbox.rs (`seccomp_filter` → ABI başına `section`), sandbox_tables.rs (üretilmiş; scripts/gen_seccomp_tables.py), scripts/vm_run.sh, check.sh'ta x86_64/i686 derleme + i686 testleri
- Sonraki adımın kullanacağı: `bash scripts/vm_run.sh armv7 --mem 128 --out <json>`
- Çalıştır: `bash scripts/vm_run.sh <armv7|aarch64>` (~10 dk, emülasyon)
- Ölçüm: qemu-system VM (kart değil), 5.10 çekirdek: tüm testler yeşil; daemon RSS armv7 732/892 KB, aarch64 808/972 KB (1/10 eklenti); Landlock yok, seccomp/ns/cgroup v2 var. Kart: ölçülmedi
- Karar: D-045, D-046, D-047
- Açık/sorun: VM'de loopback init'te açılmalı (yapıldı); i686 çalışma zamanı x86_64 eklentileri artık çalıştırıyor

### faz-1/06c-kisitli-kaynak — tamam (89d6042)
- Ne var: supervisor.rs (`PLUGIN_OOM_SCORE_ADJ`, `protect_from_oom_killer`), tests/supervisor.rs `system_oom_kills_plugin_not_runtime` (yalnız `EDGESLOT_OOM_TEST`), vm_run.sh (busybox'lı küçük kök, xz)
- Sonraki adımın kullanacağı: `Supervisor::status()` (restarts, last_exit); VM'de tek komut `bash scripts/vm_run.sh armv7 --mem 128`
- Çalıştır: `bash scripts/vm_run.sh armv7 --mem 128 --out <json>`
- Ölçüm: qemu-system VM (kart değil), 1 CPU: armv7 512 MB ve 128 MB, aarch64 512 MB — tüm testler yeşil; sistem OOM'da çekirdek yalnız hog eklentisini öldürdü; daemon RSS 732 KB (armv7). Kart: ölçülmedi
- Karar: D-048
- Açık/sorun: köprünün broker kopukluğu/disk kuyruğu testi VM'de de geçti; ayrı bir uzun kopukluk koşusu 06d'de

### faz-1/06d-dayaniklilik — tamam (4078450)
- Ne var: bulandırma testleri (proto msg.rs, edgeslotd tests/fuzz.rs, modbus-reader tests/fuzz.rs, mqtt-bridge tests/fuzz.rs, sdk ring `garbage_ring_never_panics_a_subscriber`); scripts/soak.py; chain-stage `tally`; board_run.sh `soak`
- Sonraki adımın kullanacağı: `python3 scripts/soak.py --seconds N --out <json>`; `EDGESLOT_FUZZ_ITERS` uzun bulandırma
- Çalıştır: `python3 scripts/soak.py --seconds 300`
- Ölçüm: x86 bulut (kart değil) 1500 sn, 203 öldürme: daemon RSS 3040→3084 KB, fd 18 sabit, zombi 0, 3 eklenti ayakta. Kart: ölçülmedi
- Bulunan hatalar: kuyruk uzunluğu 32-bit taşması; halka sıra no taşması (kötü niyetli yayıncı) — ikisi de düzeltildi, testli
- Açık/sorun: sdks testi check'in armv7 qemu-user aşamasında bir kez takıldı (C abone veri almadı), 23 tekrarda yeniden üretilemedi

### faz-1/07-faz1-kapisi — tamam (767ad16)
- Ne var: crates/edgeslot-bench/src/bin/gate-faz1.rs (`Device`, `Feed`, 6 denetim), scripts/gate_faz1.py, vm_run.sh VM içinde kapı koşusu
- Sonraki adımın kullanacağı: gate-faz1 kalıbı (süreç içi simülatör + broker, gerçek edgeslotd) Faz 2 kapısı için
- Çalıştır: `python3 scripts/gate_faz1.py [--skip-vm]` (~40 dk VM'lerle)
- Ölçüm: 5 koşu geçti; daemon RSS x86_64 948 KB (statik musl), armv7 VM 728 KB, aarch64 VM 808 KB; VM gecikmesi emülasyon. Kart: ölçülmedi
- Karar: D-049 (tüm testler ve kapılar sanal)
- Açık/sorun: VM'de okuyucu RSS'i 4 KB okundu (ölçüm hatası şüphesi); sdks qemu-user takılması (bir kez)

### faz-2/01-slot-paketi — tamam (9749df0)
- Ne var: edgeslotd/src/package.rs (`pack`, `inspect`, `extract`, `detect_arch`, `runnable_arches`), src/sha256.rs, CLI `pack/inspect/unpack`, docs/PACKAGE.md, tests/package.rs (saldırgan arşivler + bulandırma)
- Sonraki adımın kullanacağı: `Package.sums` (SHA256SUMS metni = imzalanacak içerik), `package::extract(path, dest, arch)`
- Çalıştır: `cargo test -p edgeslotd --test package`; check'te `package-4arch` (4 gerçek ikili)
- Ölçüm: VM'de (emülasyon) `unpack` armv7/aarch64'te kendi mimarisini seçti. aarch64 ikilisi 761→813 KB; VM daemon RSS ~840 KB (önce 728). Kart: ölçülmedi
- Karar: D-051
- Açık/sorun: VM'deki "okuyucu 4 KB" = eski çekirdekte VmRSS gecikmesi; smaps_rollup'a geçildi (çözüldü). Paket kodu daemon'u büyüttü → ayrı araç ikilisi 05'te değerlendirilecek
