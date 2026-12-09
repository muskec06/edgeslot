# Faz 20 — eski devir notları

### faz-20/01-kullanicilar-roller — tamam (3ed92aa)
- Ne var: edgeslot-fleet users.rs (Role, User, pbkdf2/hash_password/verify_password, Sessions, Limiter, required(), users_api), api.rs Caller{token,name,role} + rol denetimi (403 + access.denied), Token.role; `admin user NAME --role`; panelde kullanıcı adı/parola girişi, "Users & access" (kullanıcılar + API jetonları), "Your account" (parola), izleyicide değiştirme denetimleri gizli
- Sonraki adımın kullanacağı: `crate::users::required(m, rest)`, `Caller.role`; uyarı kuralları operator, hedefler admin olabilir
- Çalıştır: `cargo test -p edgeslot-fleet --lib users`; `echo 'parola12345' | edgeslot-fleet admin user ayse --data D`
- Ölçüm: yok (işlevsel); panel görüntüleri results/panel/2026-12-08-dark-{users,login,viewer,account}.png, konsol hatası yok
- Karar: D-142
- Açık/sorun: oturumlar bellekte (çok örnekli sunucuda paylaşılmaz); CLI ile çalışırken rolü değişen kullanıcıyı sunucu yeniden başlatmadan görmez
