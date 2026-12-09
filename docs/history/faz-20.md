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
