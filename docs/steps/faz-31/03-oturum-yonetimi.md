# 03 — Oturum yönetimi

**Amaç:** Oturumlar bellekte ve görünmez: bir yönetici, çalınan dizüstü veya işten ayrılan kişi için kullanıcının açık oturumlarını görüp kapatamıyor; SSO kullanıcısı IdP'den çıkarılsa da 12 saat içeride kalabiliyor.

**Oku:** crates/edgeslot-fleet/src/users.rs (`Sessions`, `session_caller`), oidc.rs, api.rs (`login`).

**Yapılacaklar**
- Oturum kaydı: açılış zamanı, son kullanım, adres, giriş yolu (parola / SSO / anahtar değil); kullanıcı başına liste `GET /api/v1/users/<ad>/sessions` (admin) ve `users/me/sessions`.
- Kapatma: tek oturum, kullanıcının tümü ("her yerden çıkış"); olay kaydı.
- Rol/kapsam değişikliği veya kullanıcı silinince açık oturumlar hemen yeni yetkiyle/iptal (bugünkü davranışı test et ve belgeye yaz).
- SSO oturumu için daha kısa ömür seçeneği: `--oidc-session-hours N` (varsayılan 12); süre bitince yeniden IdP'ye yönlendirme.
- Panel: Users & access'te oturum sayısı ve kapatma; kendi oturumlarım.
- Test: iki oturum, birini kapat; her yerden çıkış; SSO oturum süresi.

**Kapsam dışı:** Oturumların diske yazılması (yeniden başlatmada düşmeleri kabul), IdP back-channel logout.

**Bitti sayılır:** Testler yeşil; gerçek HTTP'de kapatılan oturum 401 alır.
