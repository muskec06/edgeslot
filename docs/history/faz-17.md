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

