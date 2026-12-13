# Faz 30 — eski devir notları

### faz-30/01-kapsamli-gecmis — tamam (30438e6)
- Ne var: store.rs `Sample.groups`/`GroupCount`; devices.rs `group_counts`, `shared`, `GROUPS`, `history_in` (`?group=`); `App.history_by`, `serve --history-by`; history.rs biçim 2; scope.rs `/history` kolu; panel `ownHistory()`; examples/history_groups.rs
- Sonraki adımın kullanacağı: scope.rs `POST devices/bulk` kolu (`new_work`), devices.rs `labels`, `valid_label`
- Çalıştır: `cargo run -p edgeslot-fleet --release --example history_groups`
- Ölçüm (x86, 10k cihaz, 64 site, 2880 örnek): örnek başına 0,28 ms; bellek +6 MB; history.bin +3,9 MB (`results/2026-12-12-history-groups.json`)
- Karar: D-199
- Açık: biçim 2'yi eski sunucu okuyamaz (geri dönüşte geçmiş kenara bırakılır)

### faz-30/02-toplu-etiket — tamam (b1c56e7)
- Ne var: groups.rs `bulk_labels` (`selector`/`devices`/`rows`, `BULK_MAX`, kapsam anahtarı koruması); scope.rs `POST devices/bulk` kolu yalnız seçicide `new_work`; panel Groups → "Import labels" (`csvRows`)
- Sonraki adımın kullanacağı: store.rs `Token`, api.rs anahtar doğrulama (`operator`), users.rs `tokens` yolları, main.rs `admin token`
- Çalıştır: `cargo test -p edgeslot-fleet --lib groups::`
- Ölçüm (x86, 1000 cihaz, tek istek): seçici/liste/satır 320–460 ms; değişmeyen yeniden içe aktarma 5 ms (`results/2026-12-12-bulk-labels.json`)
- Karar: D-200
- Açık: cihaz başına olay korunuyor (1000 cihaz = 1000 satır)

### faz-30/03-anahtar-suresi — tamam (8d842b8)
- Ne var: fleet tokens.rs (`expired`, `matches`, `Previous`, `App::rotate_token`, `tokens_tick`, `token_refusal`/`stale_token`, yerleşik kural `builtin-token-expiry`); `Token.expires/rotated/previous/expired_noted`; `POST /tokens` `expires_in_days`, `POST /tokens/<id>/rotate`; CLI `--expires-days`; panel süre sütunu, döndürme
- Sonraki adımın kullanacağı: users.rs oturum (`session_caller`, `user_login`), api.rs `login`/`session_cookie`, totp.rs
- Çalıştır: `cargo test -p edgeslot-fleet --lib tokens::`
- Ölçüm: yok (gerçek HTTP, x86: uyarı 12 s içinde, döndürmede iki sır geçişte 200; `results/2026-12-13-token-expiry.json`)
- Karar: D-201
- Açık: panel oturumu anahtarla açıldıysa çerez anahtarın kendisi: süre bitince oturum da düşer (doğru)
