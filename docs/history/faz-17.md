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

