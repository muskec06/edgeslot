# Faz 24 devir notları

## Faz 24

**Sahada işletme: takılan cihaz yayını bekletmez, hesap başkasınca kilitlenemez, TOTP QR ile kurulur, geçmiş dosyası diski yormaz, güncellemeler bakım penceresinde (kapı kararı: devam, D-170). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-yayin-zaman-asimi](steps/faz-24/01-yayin-zaman-asimi.md) | tamam | (dc073e8) |
| [02-totp-qr](steps/faz-24/02-totp-qr.md) | tamam | (e0c4dd5) |
| [03-gecmis-yazim-maliyeti](steps/faz-24/03-gecmis-yazim-maliyeti.md) | tamam | (a0a3c8d) |
| [04-bakim-penceresi](steps/faz-24/04-bakim-penceresi.md) | tamam | (ce7d8c3) |
| [05-faz24-kapisi](steps/faz-24/05-faz24-kapisi.md) | tamam | (bu commit) |

### faz-24/01-yayin-zaman-asimi — tamam (dc073e8)
- Ne var: fleet rollouts.rs `TargetState::TimedOut`, `Rollout.deadline` + `Rollout::deadline()` (varsayılan timeout + 3×soak + 600), devam ettirmede duraklama süresi `since`'e eklenir; users.rs `Limiter::with_tries`, `NAME_TRIES`; api.rs `user_limiter` (ad+adres), `name_limiter` (100/dk), `code_limiter`; panel "Timed out" durumu, sağlık kutucuğunda deadline
- Sonraki adımın kullanacağı: yok (02 panel JS)
- Çalıştır: `cargo test -p edgeslot-fleet --lib stuck_on_trial one_address_cannot`
- Ölçüm: yok
- Karar: D-171; SECURITY.md F6 güncellendi
- Açık: soak süresi cihaz çevrimdışı olsa da dolar (son nabız eski kalsa da sağlıklı sayılabilir); çok adresli saldırı adı dakikalık kilitleyebilir

### faz-24/02-totp-qr — tamam (e0c4dd5)
- Ne var: fleet web/qr.js (`QR.encode`, `QR.svg`, `QR.capacity`; bayt kipi, M, sürüm 1–10), web.rs `/qr.js`, index.html, hesap sayfasında QR kutusu (`.qr-box`); scripts/qr_test.js (12 sembol, kayıtlı özet + zbarimg varsa geri okuma); check.sh `panel-qr` aşaması
- Sonraki adımın kullanacağı: yok (03 history.rs'e döner)
- Çalıştır: `node scripts/qr_test.js`
- Ölçüm: yok; zbarimg 12/12 sembolü ve paneldeki QR'ı ekran görüntüsünden kurulum bağlantısıyla aynı çözdü (x86)
- Karar: D-172; zbar-tools yalnız bu kapsayıcıya apt ile kuruldu (check onsuz da geçer)
- Açık: gerçek telefon uygulamasıyla denenmedi

### faz-24/03-gecmis-yazim-maliyeti — tamam (a0a3c8d)
- Ne var: fleet history.rs `write_history` (günlük kaydı veya anlık görüntü), `save_history` → `Written {snapshot, bytes, hold}`, `JOURNAL` (history.log, `ESFJRNL1`), `records`, `measure_snapshot`, `CHUNK`=256; metrics.rs `encode(e, since, chunk)` (parçalı kilit), `apply` (yeniden oynatma, iki kez uygulanırsa değişmez); App `history_mark`; çevrimdışı yedek günlüğü de alır; examples/history_size.rs önce/sonra ölçer
- Sonraki adımın kullanacağı: yok
- Çalıştır: `cargo run -p edgeslot-fleet --release --example history_size -- 10000`
- Ölçüm (x86): 10k cihaz × 8 anahtar: kilit 163 → 4,3 ms; 5 dk yazımı 198 MB → 5,7 MB (95 ms); günde 57 → 4,8 GB; okuma 1,3 s (results/2026-12-10-fleet-history-journal.json)
- Karar: D-173; `--history-every` 300 s kaldı
- Açık: nabız yükü altında p99 ayrıca ölçülmedi (kilit tutma süresi üst sınır olarak ölçüldü)

### faz-24/04-bakim-penceresi — tamam (ce7d8c3)
- Ne var: fleet windows.rs (`Window`, `Slot`, `open(now)` gece yarısını aşan aralık + sabit UTC ofseti, `opens_in`, `allowed(data, device, now)`, `from_body`, `window_api` GET/POST/DELETE /windows, yazma yalnız admin); store kind `windows` (yedekte); rollouts.rs `ignore_windows` (admin, yoksa 403), `WAITING`, sayım `waiting_window`, olay `rollout.waiting`; configs.rs `for_heartbeat(data, d, open)` pencere dışında içerik göndermez; panel: Rollouts sayfasında pencere kartı/formu, "Waiting for window" durumu, acil yayın kutusu
- Sonraki adımın kullanacağı: `crate::windows::allowed`
- Çalıştır: `cargo test -p edgeslot-fleet --lib windows window` · `cargo test -p edgeslot-tool --test fleet maintenance_window`
- Ölçüm: yok
- Karar: D-174
- Açık: elle pin, kanal ve uzak eylemler pencereyle tutulmaz (bilinçli); yaz saati yok (sabit ofset); bekleyen cihaz dalgayı süresiz bekletir

### faz-24/05-faz24-kapisi — tamam (bu commit)
- Ne var: scripts/gate_faz24.py (lockout 127.0.0.2'den gerçek HTTP, qr, journal, timeout, window, faz 23'ün totp/metrics/history'si, units); results/2026-12-10-gate-faz24.json 9/9; faz raporu; docs/steps/faz-25/01–05
- Sonraki adımın kullanacağı: SECURITY.md faz-22/06 bölümü (uç denetimi 2'nin tabanı)
- Çalıştır: `python3 scripts/gate_faz24.py --quick`
- Ölçüm (x86): 10k cihaz, kilit tutma 4,1 ms (parçalı) / 1,2 ms (günlük); /metrics medyan 17,4 ms; musl 2,41 MB; panel 196 KB
- Karar: D-175 (devam; Faz 25 tanımlandı)
- Açık: uç tarafın son güvenlik denetimi faz-22/06'da; ajan kendini güncelleme ve yapılandırma yazımı Faz 25/01'de denetlenecek

