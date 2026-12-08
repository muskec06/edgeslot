# 01 — Kullanıcılar ve roller

**Amaç:** Kurumsal kullanım: her operatör kendi hesabıyla girer, yetkisi rolüne göre sınırlıdır, denetim izinde adıyla görünür.

**Oku:** crates/edgeslot-fleet/src/api.rs (operator, login, Caller), docs/FLEET.md (Operator API).

**Yapılacaklar**
- Kayıt `User`: ad, e-posta yok (yalnız kullanıcı adı), rol `admin|operator|viewer`, parola özeti (PBKDF2-HMAC-SHA256, std + mevcut sha256; tuz, ≥100k tur), oluşturma/son giriş.
- `POST /api/v1/session` kullanıcı adı + parola ile de; mevcut jetonlar `admin` rolünde kalır (geri uyumlu).
- Rol denetimi: viewer yalnız GET; operator dağıtım/config/cihaz değişikliği; admin kullanıcı ve jeton yönetimi. 403 + olay.
- `edgeslot-fleet admin user <ad> --role admin` (parola stdin'den); `GET/POST/PATCH/DELETE /api/v1/users`.
- Giriş denemesi sınırı (IP başına, dakikada 10).
- Panel: giriş formunda kullanıcı adı/parola; "Users" sayfası (admin); rolü olmayan düğmeler gizli.

**Bitti sayılır:** API testleri (her rol × her uç nokta sınıfı); panel görüntüsü.
