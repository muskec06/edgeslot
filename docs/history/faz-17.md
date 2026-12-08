# Faz 17 — eski devir notları

### faz-17/01-kapsam — tamam (9762052)
- Ne var: D-134 (kapı: devam, kapsam taslaktaki gibi); Faz 16 tablosu ve notları docs/history/faz-16.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-17/02-compose-degisken.md; compose.rs `read`, `env_files`
- Karar: filo paneli, yayın, kart yine ertelendi (kullanıcı kararı)

### faz-17/02-compose-degisken — tamam (5e427cc)
- Ne var: compose.rs `Vars` (`load(dir)`: `.env` + süreç ortamı; `expand()`: `$$`, `$X`, `${X}`, `:-`, `-`, `:+`, `+`, `:?`, `?`, iç içe varsayılan; `expand_value()`), `env_lines()` (env_file ve .env ortak); `services()` her servisin değerlerini açar, tanımsızı nota yazar
- Sonraki adımın kullanacağı: `Vars` (secrets/configs dosya yolları da açılmış değerlerden gelir)
- Çalıştır: `cargo test -p edgeslot-tool --lib variables_come`
- Ölçüm: yok (işlevsel test; x86)
- Karar: D-135

### faz-17/03-compose-secrets-configs — tamam (3b8b32f)
- Ne var: compose.rs `shared_file()` (kısa/uzun biçim, üst düzey `file:`; hedef kuralları) → `volume("<dosya>:<hedef>:ro")`; üst düzey tanımlar da `Vars` ile açılır; test `file_secrets_and_configs_are_bound_read_only`
- Sonraki adımın kullanacağı: yok (04 yerel sınır ölçümü bağımsız)
- Çalıştır: `cargo test -p edgeslot-tool --lib file_secrets`
- Ölçüm: yok (işlevsel test; x86)
- Karar: D-136
- Açık/sorun: yerel yolda servis başına tek bağlı dosya kuralı secrets için de geçerli (fazlası not); supervisor testi `a_dependency_that_never_gets_ready…` geçici port çakışmasıyla bir kez düştü: port artık bağlı tutulan soketten (dinlemeyen)


## Faz 17

**Compose değişkenleri (`.env`, `${VAR}`), `secrets`/`configs` dosyaları, yerel sınırın cgroup v2'de ölçümü, ARM ölçümü (D-134). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-17/01-kapsam.md) | tamam | (9762052) |
| [02-compose-degisken](steps/faz-17/02-compose-degisken.md) | tamam | (5e427cc) |
| [03-compose-secrets-configs](steps/faz-17/03-compose-secrets-configs.md) | tamam | (3b8b32f) |
| [04-yerel-sinir-vm](steps/faz-17/04-yerel-sinir-vm.md) | tamam | (57be41c) |
| [05-arm-yerel-faz17](steps/faz-17/05-arm-yerel-faz17.md) | tamam | (f1a7e9d) |
| [06-faz17-kapisi](steps/faz-17/06-faz17-kapisi.md) | tamam | (bu commit) |


### faz-17/04-yerel-sinir-vm — tamam (57be41c)
- Ne var: scripts/native_limits_check.py (compose: mosquitto 64m/0.5 CPU, alpine "hog" 16m'de 64 MB doldurur; mirror.gcr.io + blob önbelleği; systemd varsa `systemd-run --scope -p Delegate=yes`; eklenti cgroup'u `slot-<ad>`: memory.max, cpu.max, memory.current, oom_kill; run.json); import.rs `applet_first()`: busybox/toybox bağdan (`/bin/sh`) çağrılınca applet adı ilk argüman (hata düzeltmesi + test)
- Sonraki adımın kullanacağı: `sudo python3 scripts/native_limits_check.py --label "$L" --out native-limits-aarch64-native.json`
- Ölçüm (x86 kapsayıcı): cgroup ölçülmedi — "cgroup v2 controller 'memory' not delegated" (RLIMIT_DATA'ya düştü); mosquitto çalışıyor (RSS 1,5 MB), hog 16 MB'da ayıramayıp code 1 ile çıktı, 4 kez yeniden başlatıldı. Kart: ölçülmedi
- Açık/sorun: compose `entrypoint: ["/bin/sh", ...]` alpine'de önceden `busybox -c` olarak paketleniyordu (127); düzeldi
- Ara rapor: docs/reports/2026-12-08-faz-17-ara-1.md

### faz-17/05-arm-yerel-faz17 — tamam (f1a7e9d)
- Ne var: arm-native.yml "Faz 17 checks" (cgroup bilgisi, native_limits_check, compose değişken/secrets/env_file/sınır birim testleri); results/2026-12-08-{native-limits,compose-vars,cgroup}-aarch64-native.*
- Sonraki adımın kullanacağı: results/2026-12-08-native-limits-aarch64-native.json (measured, passed)
- Çalıştır: arm-native iş akışı (workflow_dispatch)
- Ölçüm (aarch64 bulut VM, systemd 255 scope Delegate=yes, cgroup v2): mosquitto memory.max 67108864, cpu.max "50000 100000", memory.current 2,2 MB, RSS 1,3 MB; hog memory.max 16777216, oom_kill 5, last_exit "oom", 4 yeniden başlatmadan sonra failed; birim testleri 4/4. Kart: ölçülmedi
- Açık/sorun: yerel sınır kök olmayan çalışma zamanında / systemd'siz kartta denenmedi (install.sh servis birimi Delegate=yes mi, 06'da bakılacak)

### faz-17/06-faz17-kapisi — tamam (4cd8a09)
- Ne var: scripts/gate_faz17.py (native, limits, serial, units, tmp, profile, arm) 7/7; results/2026-12-08-gate-faz17.json; docs/steps/faz-18/01..06 taslağı; faz raporu
- Sonraki adımın kullanacağı: kapı kararı "Devam (taslak)" (2026-12-08) → faz-18/01 DECISIONS'a D-137 olarak yazar
- Çalıştır: `sudo python3 scripts/gate_faz17.py --out results/<tarih>-gate-faz17.json` (podman)
- Ölçüm (x86 kapsayıcı): yerel sınır ölçülmedi (memory devredilmemiş; RLIMIT yedeği: hog code 1, 4 yeniden başlatma, mosquitto RSS 1,5 MB); node-red sınırlı 1880 17,2 s, 39,5 MB / 256 MB. ARM: VM sonuçları. Kart: ölçülmedi
- Açık/sorun: install.sh birimi `Delegate=` vermiyor (faz-18/02)
