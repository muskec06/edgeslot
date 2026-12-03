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
