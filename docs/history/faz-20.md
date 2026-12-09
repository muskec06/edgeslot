# Faz 20 — eski devir notları

### faz-20/01-kullanicilar-roller — tamam (3ed92aa)
- Ne var: edgeslot-fleet users.rs (Role, User, pbkdf2/hash_password/verify_password, Sessions, Limiter, required(), users_api), api.rs Caller{token,name,role} + rol denetimi (403 + access.denied), Token.role; `admin user NAME --role`; panelde kullanıcı adı/parola girişi, "Users & access" (kullanıcılar + API jetonları), "Your account" (parola), izleyicide değiştirme denetimleri gizli
- Sonraki adımın kullanacağı: `crate::users::required(m, rest)`, `Caller.role`; uyarı kuralları operator, hedefler admin olabilir
- Çalıştır: `cargo test -p edgeslot-fleet --lib users`; `echo 'parola12345' | edgeslot-fleet admin user ayse --data D`
- Ölçüm: yok (işlevsel); panel görüntüleri results/panel/2026-12-08-dark-{users,login,viewer,account}.png, konsol hatası yok
- Karar: D-142
- Açık/sorun: oturumlar bellekte (çok örnekli sunucuda paylaşılmaz); CLI ile çalışırken rolü değişen kullanıcıyı sunucu yeniden başlatmadan görmez

### faz-20/02-uyarilar — tamam (acba4d7)
- Ne var: edgeslot-fleet alerts.rs (AlertRule, Alert, hits, alerts_tick, enqueue, deliver_due, alert_api); devices.rs tick'te alerts_tick, summary.alerts_open; main.rs teslim iş parçacığı; demo 4 yalnız-panel kuralı; panelde Alerts sayfası, üst çubukta açık uyarı rozeti, Activity "Alerts" filtresi
- Sonraki adımın kullanacağı: `GET /api/v1/alerts`, `/alert-rules`, olay türleri `alert.open|resolved|sent|failed|ack|rule`
- Çalıştır: `cargo test -p edgeslot-fleet --lib alerts`
- Ölçüm: yok (işlevsel); results/panel/2026-12-09-dark-alerts.png, demo 24'te ~1 dk'da 5 açık uyarı, konsol hatası yok
- Karar: D-143
- Açık/sorun: panelin genel adresi bilinmediği için bildirimde panel bağlantısı yok (`--public-url` adayı)

### faz-20/03-canli-gunluk — tamam (ad9ce3c)
- Ne var: edgeslot-fleet logs.rs (Logs, Watch, requests, logs_watch, logs_upload); nabız yanıtında `logs`; edgeslot-tool fleet.rs (LogRequest, read_log, Fleet::follow_logs), ajan `--state-dir`; demo cihazları sahte günlük satırı yollar; panelde cihaz sayfasında "Logs" kartı (eklenti seçimi, canlı, takip, WARN/ERROR renkli)
- Sonraki adımın kullanacağı: ajan systemd biriminde `--state-dir` edgeslotd'unkiyle aynı olmalı
- Çalıştır: `cargo test -p edgeslot-tool --test fleet a_watched_plugin_log`
- Ölçüm: yok (işlevsel); results/panel/2026-12-09-dark-device-logs.png, konsol hatası yok
- Karar: D-144
- Açık/sorun: izleme sırasında ajan yalnız günlük yükler, kurulum turu `--every`'de kalır; satırlar yalnız sunucu belleğinde

### faz-20/04-kurulum — tamam (ffe3ff3)
- Ne var: edgeslot-fleet dist.rs (`GET /install.sh`, `/dist/<dosya>`, `/dist/keys/<ad>.pub`, `/dist/fleet.env`), `serve --dist DIR [--dist-repo] [--dist-channel]`; install.sh `--fleet --enroll-token --name` (jeton 600 izinli agent.env'de, birimde Delegate=yes, `--prefix`'te birimler yazılır); packaging/edgeslot-fleet.service, Caddyfile.example; panel Enrollment tek satır komutu; check.sh'de ShellCheck aşaması
- Sonraki adımın kullanacağı: `curl -fsSL <sunucu>/install.sh | sudo sh -s -- --fleet <sunucu> --enroll-token ese_...`
- Çalıştır: `FLEET_BIN=target/x86_64-unknown-linux-musl/release/edgeslot-fleet sh scripts/test_install_sh.sh <dist>`
- Ölçüm: yok (işlevsel); kurulum testi 22/22 (7'si filo), ShellCheck temiz; results/panel/2026-12-09-dark-enroll-install.png
- Karar: D-145
- Açık/sorun: gerçek systemd'li temiz kapsayıcıda/kartta denenmedi (--prefix ile sınandı); sürüm anahtarı ilk kullanımda güvenle alınıyor

### faz-20/05-yatirimci-demo — tamam (f66785b)
- Ne var: edgeslot-fleet demo.rs (`serve --demo N --story`: CHAPTERS 8 bölüm, Story, act, operate, Fleet::tell; kocaeli 110–220 s çevrimdışı, `poll_ms = 0` reddi); info'da `story`; summary'de `last_24h`; panelde hikâye bandı ve "Last 24 hours" kartı; scripts/demo_video.js; docs/DEMO.md (TR/EN konuşma akışı, sorular)
- Sonraki adımın kullanacağı: `node scripts/demo_video.js <url> <token> <dir>` (çıkış 1 = konsol hatası), `GET /api/v1/info` → `story.chapter`
- Çalıştır: `cargo test -p edgeslot-fleet --lib story`
- Ölçüm: yok (işlevsel); results/demo/2026-12-09-story.mp4 (6 dk gerçek zaman, 4× hızla 92 s, 1280 px) + 10 görüntü; demo_video konsol hatası yok; 548 test
- Karar: D-146
- Açık/sorun: hikâye veri klasörü başına bir kez anlamlı (tekrar için yeni `--data`); demo uyarı kuralı device.offline 1 dk

## Faz 20

**Ürünleşme: kullanıcılar/roller, uyarılar, canlı günlük, tek satır kurulum, yatırımcı demosu (kapı kararı: devam, D-141). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kullanicilar-roller](steps/faz-20/01-kullanicilar-roller.md) | tamam | (3ed92aa) |
| [02-uyarilar](steps/faz-20/02-uyarilar.md) | tamam | (acba4d7) |
| [03-canli-gunluk](steps/faz-20/03-canli-gunluk.md) | tamam | (ad9ce3c) |
| [04-kurulum](steps/faz-20/04-kurulum.md) | tamam | (ffe3ff3) |
| [05-yatirimci-demo](steps/faz-20/05-yatirimci-demo.md) | tamam | (f66785b) |
| [06-faz20-kapisi](steps/faz-20/06-faz20-kapisi.md) | tamam | (ca404c0) |

### faz-20/06-faz20-kapisi — tamam (ca404c0)
- Ne var: scripts/gate_faz20.py (roller, webhook uyarısı açılır/kapanır, gerçek edgeslotd'den canlı günlük, temiz Alpine kapsayıcısında tek satır kurulum + kayıt, demo hikâyesi videosu, birim testleri, boyut), results/2026-12-09-gate-faz20.json (6/6), Faz 21 adım dosyaları, faz raporu
- Sonraki adımın kullanacağı: gate betiklerinde oturum çerezli istek `X-Edgeslot-Panel: 1` ister
- Çalıştır: `python3 scripts/gate_faz20.py --out results/<tarih>-gate-faz20.json` (~11 dk; demo 6 dk paralel)
- Ölçüm (x86): uyarı 8 s'de FIRING, geri gelince 122 s'de RESOLVED; günlük satırı 2 s'de; kapsayıcı kurulumu kayıtlı (x86_64); edgeslot-fleet musl x86_64 1,96 MB, aarch64 1,70 MB, gömülü panel 153 KB; kart ölçülmedi
- Karar: D-147 (kapı: devam, Faz 21; boyut kabul)
- Açık/sorun: RESOLVED bildirimi açılış mesajını tekrarlıyor ("is offline") → faz-21/03
