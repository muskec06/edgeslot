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


