# Faz 23 devir notları

## Faz 23

**Çalışma zamanı OTA ve işletim güveni: edgeslot/edgeslotd filodan imzalı ve geri alınabilir güncellenir, kademeli yayınlanır; panelde TOTP; Prometheus `/metrics`; kalıcı saha geçmişi (kapı kararı: devam, D-164). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-calisma-zamani-ota](steps/faz-23/01-calisma-zamani-ota.md) | tamam | (dbd2987) |
| [02-calisma-zamani-yayini](steps/faz-23/02-calisma-zamani-yayini.md) | tamam | (6feba67) |
| [03-iki-asamali-giris](steps/faz-23/03-iki-asamali-giris.md) | tamam | (56fa8eb) |
| [04-sunucu-gozlemi](steps/faz-23/04-sunucu-gozlemi.md) | tamam | (2d3ab19) |
| [05-kalici-saha-gecmisi](steps/faz-23/05-kalici-saha-gecmisi.md) | tamam | (db3a266) |
| [06-faz23-kapisi](steps/faz-23/06-faz23-kapisi.md) | tamam | (bu commit) |


### faz-23/01-calisma-zamani-ota — tamam (dbd2987)
- Ne var: edgeslotd selfupdate.rs `Runtime::start_named(root, name, require_ok, log)`, `healthy()`, `running()`, sunucuya ulaşamayan denemede geri dönüş; edgeslot `--version`, ajan döngüsünde `exec_self`, `AGENT_SLOT`, nabızda `agent`; release.sh `edgeslot-<v>.slot`; install.sh ajanı slot olarak kurar (`/usr/local/bin/edgeslot` → göreli bağ)
- edgeslotd OTA'sı D-056'dan beri vardı; adım ajan ikilisine daraltıldı (adım dosyasında not)
- Sonraki adımın kullanacağı: nabız `agent` alanı (sunucu henüz saklamıyor), `failed` listesinde `edgeslot <v>`; yayın/pin paket adı `edgeslotd`/`edgeslot`
- Çalıştır: `cargo test -p edgeslot-tool --test fleet an_agent_updates_itself`
- Ölçüm: yok (x86 testi 23 s, çoğu 13 s deneme süresi)
- Karar: D-165
- Açık: test kancası `EDGESLOT_TEST_BROKEN_AGENT`; `--version` sınamasını geçip deneme sayacına ulaşmadan çöken ikili geri dönmez (edgeslotd için de aynı)

### faz-23/02-calisma-zamani-yayini — tamam (6feba67)
- Ne var: fleet devices.rs `RUNTIME_PACKAGES`, `installed(status, pkg)` (çalışma zamanı/ajan: `trial` → `running`), `clean_runtime`, satırda `agent`, `?runtime=`/`?agent=`, özette `agents`; rollouts.rs hedefleri yalnız slotu olan cihazlar, denemedeki hedef beklemez; releases.rs kullanım sayımı; ajan nabzında `runtime` (update.json alanları); panel: "Agent versions" kartı, cihaz kutucuğunda ajan sürümü + tutulmayan güncelleme; demo ajan sürümleri
- Sonraki adımın kullanacağı: yok (03 users.rs'e döner)
- Çalıştır: `cargo test -p edgeslot-tool --test fleet agent_rollout`
- Ölçüm: yok (iki gerçek ajanlı test x86'da 28,6 s)
- Karar: D-166
- Açık: kartta denenmedi; denemesi bitmeyen cihaz yayın zaman aşımına düşmez (ajan denemesi en çok 3 tur + 10 s)

### faz-23/03-iki-asamali-giris — tamam (56fa8eb)
- Ne var: fleet totp.rs (`sha1`, `hmac_sha1`, `hotp`, `base32`, `check`, `uri`); users.rs `User.{totp, totp_pending, totp_step, recovery}`, `User::new`, `second_factor`, `own_2fa` (`users/me/2fa`, `/confirm`, `/recovery`, `/disable`), `DELETE users/<ad>/2fa`, genel `Limiter<K>` + `App.user_limiter`, `needs_2fa`; `serve --require-2fa`, `admin user --reset-2fa`; panel: giriş kod alanı, hesap sayfası kurulum/kurtarma/kapatma, kullanıcılar 2FA sütunu + sıfırlama
- Sonraki adımın kullanacağı: yok (04 http.rs sayaçları ve api.rs `healthz`)
- Çalıştır: `cargo test -p edgeslot-fleet --lib totp users`
- Ölçüm: yok; RFC 2202/4226/6238 vektörleri geçiyor; panel akışı Playwright ile uçtan uca denendi (x86)
- Karar: D-167; SECURITY.md F6 düzeltildi (kullanıcı adı başına sınır)
- Açık: QR kod yok (otpauth metni + anahtar); kullanıcı adı bilen biri o hesabı başarısız denemelerle dakika dakika kilitleyebilir

### faz-23/04-sunucu-gozlemi — tamam (2d3ab19)
- Ne var: fleet observe.rs (`Stats::record`, `class`, `OPEN`, `App::metrics_text`, `App::ready`, `Lock`, `find_last_backup`); api.rs `GET /metrics` (her rolden token), `GET /readyz`, `handle` istek sayar; http.rs okuyucu açık bağlantıyı sayar; `serve --metrics-listen ADDR` (tokensız, yalnız /metrics + probe'lar); FLEET.md "Monitoring the server" (kazıma + 2 uyarı kuralı)
- Sonraki adımın kullanacağı: yok (05 metrics.rs halkalarını diske yazar)
- Çalıştır: `cargo test -p edgeslot-fleet --lib observe metrics_need`
- Ölçüm: 10 000 demo cihazda `/metrics` medyan 13,6 ms, p95 18,9 ms (x86, hedef < 50 ms; results/2026-12-10-fleet-metrics.json)
- Karar: D-168; veri klasörü kilidi zaten vardı (serve.lock), readyz onun dosyasının yerinde olduğuna bakar
- Açık: istek sayaçları her açılışta sıfırlanır; yedek zamanı yalnız sunucu üzerinden alınan yedeği görür (`--data` ile çevrimdışı yedek sayılmaz)

### faz-23/05-kalici-saha-gecmisi — tamam (db3a266)
- Ne var: fleet history.rs (`App::save_history`, `load_history`, `history_bytes`, `check`; ESFHIST1 + SHA-256), metrics.rs `Enc`/`Dec`, `Metrics::encode/decode`, `preview_csv`; `serve --history-every` (300 s, 0: yalnız kapanışta), SIGTERM/SIGINT'te yazıp çıkar; yedekte `history.bin` (`admin backup --no-history`, `?history=0`); `preview?...&format=csv`, panelde grafik "CSV" bağlantısı; examples/history_size.rs
- Sonraki adımın kullanacağı: kapı `tests/serve.rs field_data_history_survives_a_restart` ve `history_size` örneğini koşabilir
- Çalıştır: `cargo test -p edgeslot-fleet --test serve field_data`
- Ölçüm: 10 000 cihaz × 8 anahtar, halkalar dolu: 198 MB, yazma 1,25 s, okuma 1,1 s (x86; results/2026-12-10-fleet-history-file.json)
- Karar: D-169 (D-148/D-157 değişti); signal-hook fleet'e eklendi (ağaçta zaten vardı)
- Açık: 10k filoda 5 dk'lık yazım günde ~57 GB (belgede uyarı, `--history-every`); kodlama sırasında metrik kilidi nabızları kısa süre bekletir (ölçülmedi)

### faz-23/06-faz23-kapisi — tamam (bu commit)
- Ne var: scripts/gate_faz23.py (totp, history, metrics, agent_ota, rollout, runtime, security, units, size; `--quick`); results/2026-12-10-gate-faz23.json; faz raporu; docs/steps/faz-24/01..05
- Sonraki adımın kullanacağı: gate_faz23 içindeki `totp()`, `check_*` işlevleri faz 24 kapısında yeniden kullanılabilir
- Çalıştır: `python3 scripts/gate_faz23.py --quick` (tam: ~10 dk)
- Ölçüm: 8/8; /metrics 10 000 cihazda medyan 12,1 ms; history.bin 198 MB, yazma 1,8 s (x86)
- Karar: D-170 (devam, Faz 24)
- Açık: edgeslotd OTA'sı filo yayınıyla uçtan uca birlikte denenmedi (parçalar ayrı testlerde)
