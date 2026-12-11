# Faz 25 devir notları

### faz-25/01-uc-guvenlik-denetimi-2 — tamam (a696b97)
- Ne var: SECURITY.md "Audit faz-25/01" (U1–U5); edgeslot-tool fleet.rs `write_config` (.config 0750, dosya 0640, slot sahibi), `write_private` (0600: fleet-desired.json, fleet-configs.json), `MAX_ANSWER` 16 MiB (`Capped`), `read_log` O_NOFOLLOW|O_NONBLOCK, `pin_server_key`, `plain_http_warning`; main.rs `--server-key`, `<cache>/agent.lock`; install.sh `--server-key`
- Sonraki adımın kullanacağı: yok (02 sunucu tarafı)
- Çalıştır: `cargo test -p edgeslot-tool --lib fleet::` · `cargo test -p edgeslot-tool --test fleet second_agent`
- Ölçüm: yok; fuzz: 3000 rastgele yanıt + anahtarla imzalı 2000 kötü adlı yapılandırma (x86)
- Karar: D-176
- Açık: `--server-key` ve https olmadan ilk temas anahtarı belirler (uyarı var); Landlock kartta denenmedi

