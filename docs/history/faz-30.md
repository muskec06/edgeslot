# Faz 30 — devir notları (arşiv)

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

### faz-30/04a-oidc-sunucu — tamam (1b9bff5)
- Ne var: fleet oidc.rs (`Oidc`, `Mapping`/`Rule`, `check_token`, `App::oidc_start`/`oidc_callback`, `b64url`, `form`); rsa.rs (`verify`, PKCS#1 v1.5 + SHA-256, Montgomery); `User.sso`; `GET /api/v1/oidc/start|callback`; `/info` `sso`; `serve --oidc-issuer/--oidc-client-id/--oidc-secret-file/--oidc-map`
- Sonraki adımın kullanacağı: `/info` `sso` (giriş düğmesi), `/api/v1/oidc/start`, `user_json` `sso`, `oidc::page` (hata sayfası, panel görünümüne alınacak)
- Çalıştır: `cargo test -p edgeslot-fleet --lib oidc::`
- Ölçüm: yok (sahte IdP ile tam akış + 6 red testi, x86)
- Karar: D-202
- Açık: rol/kapsam her girişte IdP'den yeniden yazılır (admin değişikliği bir sonraki girişe kadar); gerçek IdP ile denenmedi (dış hesap gerekir)

### faz-30/04b-oidc-panel — tamam (08b630a)
- Ne var: `GET /api/v1/sso` (oturumsuz: düğme ve `--oidc-label`); oidc.rs `card`/`page` panel görünümlü sayfa (CSP'li), eşleşmesiz girişe sade mesaj; panel giriş ekranında "Sign in with …" (`ssoButton`), Users & access'te SSO rozeti, parola sıfırlama yok; scripts/mock_idp.py (sahte IdP, test anahtarı); FLEET.md ve SECURITY.md SSO bölümleri
- Sonraki adımın kullanacağı: kapı için `python3 scripts/mock_idp.py --port N` + `serve --oidc-*`
- Çalıştır: `python3 scripts/mock_idp.py --port 9440` ve FLEET.md "Single sign-on" komutu
- Ölçüm: yok (Playwright x86: iris-op izmir kapsamlı operatör, 6/24 cihaz; bob reddedildi; SSO kullanıcısına parola girişi 401; `results/2026-12-13-oidc-panel.json`)
- Karar: yok (D-202 geçerli)
- Açık: giriş ekranındaki 2FA kod alanı `.field` kuralı yüzünden hep görünüyordu; genel `[hidden]` kuralıyla düzeldi

### faz-30/05-yedek-kalintilari — tamam (cecf3fe)
- Ne var: store.rs `backup_spool` (küçük tablolar + olay dosyası uzunlukları tek kilitte, `devices_json` `BACKUP_CHUNK`=256'şar kilitte), `events_where(needles, keep)` (kilit dışında okuma, satır ön süzgeci; `all_events` bunu kullanır); report.rs `REPORT_NEEDLES`; history.rs `check_file` (parça parça); main.rs çevrimdışı yedek geçmişi dosyadan akıtır; examples/audit_scan.rs
- Sonraki adımın kullanacağı: kapı için `scripts/history_load.py --runs quiet,backup`, `cargo run -p edgeslot-fleet --release --example audit_scan`
- Çalıştır: `cargo test -p edgeslot-fleet --lib backup::`
- Ölçüm (x86, 10k+10k): yedekte en uzun nabız 37,6 ms (önce 141; sessiz 39,0), RSS +13 MB; 1 M olay: rapor okuması 190 ms, +6 MB, kilit beklemesi yok (eski 356 ms kilit); çevrimdışı yedek 13,9 MB (`results/2026-12-13-backup-chunks.json`)
- Karar: D-203
- Açık: varsayılan döndürme ~200 bin olay tutar; 1 M ancak büyük `events_max` ile

## Faz 30

**Kurumsal kimlik ve saha yönetimi: kapsamlı hesaba filo geçmişi, toplu etiket atama, API anahtarı süresi ve döndürme, OIDC ile panel girişi, yedeğin kalıntıları (kapı kararı: devam, D-198). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsamli-gecmis](steps/faz-30/01-kapsamli-gecmis.md) | tamam | (30438e6) |
| [02-toplu-etiket](steps/faz-30/02-toplu-etiket.md) | tamam | (b1c56e7) |
| [03-anahtar-suresi](steps/faz-30/03-anahtar-suresi.md) | tamam | (8d842b8) |
| [04a-oidc-sunucu](steps/faz-30/04a-oidc-sunucu.md) | tamam | (1b9bff5) |
| [04b-oidc-panel](steps/faz-30/04b-oidc-panel.md) | tamam | (08b630a) |
| [05-yedek-kalintilari](steps/faz-30/05-yedek-kalintilari.md) | tamam | (cecf3fe) |
| [06-faz30-kapisi](steps/faz-30/06-faz30-kapisi.md) | tamam | (d0bd3c8) |

### faz-30/06-faz30-kapisi — tamam (d0bd3c8)
- Ne var: scripts/gate_faz30.py (`check_history`, `check_bulk30`, `check_tokens`, `check_oidc` sahte IdP + http.client, `check_backup30` en uzun < 50 ms, `check_audit_scan`; önceki kapıların kontrolleri); tokens.rs: döndürmede geçiş 0 olsa da eski sır `previous`'ta tutulur (red `token_rotated`)
- Sonraki adımın kullanacağı: devices.rs `history_in`/`group_counts`, `App.history_by`
- Çalıştır: `python3 scripts/gate_faz30.py --out results/<tarih>-gate-faz30.json`
- Ölçüm (x86): 23/23; yedekte en uzun 40,8 ms (sessiz 41,0); 1 M olay 177 ms, kilit beklemesi 0,003 ms; kilit testi 40/40 (`results/2026-12-13-gate-faz30.json`)
- Karar: D-204
