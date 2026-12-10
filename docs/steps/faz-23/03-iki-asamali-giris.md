# 03 — Panelde iki aşamalı giriş

**Amaç:** Parola ile giren kullanıcılar için TOTP (RFC 6238) ikinci adım; yönetici zorunlu kılabilsin.

**Oku:** crates/edgeslot-fleet/src/users.rs (oturum, parola, giriş sınırı), web/app.js (login), docs/SECURITY.md F6.

**Yapılacaklar**
- Kullanıcı başına TOTP sırrı (kayıt; QR yerine `otpauth://` metni + elle anahtar), 10 tek kullanımlık kurtarma kodu (özetleri saklanır).
- Giriş: parola doğru → ikinci adım; aynı kodun tekrar kullanımı reddedilir; deneme sınırı kullanıcı başına (F6'yı da kapatır).
- `serve --require-2fa`: kaydı olmayan kullanıcı yalnız kayıt sayfasını görür. Yedek/geri yüklemeye dahil.
- HMAC-SHA1 için yeni bağımlılık gerekirse önce mevcut sha1/hmac crate'lerine bak.

**Kapsam dışı:** SSO/OIDC (dış hizmet kararı kullanıcıda), WebAuthn.

**Bitti sayılır:** RFC 6238 test vektörleri; giriş akışı birim testleri; panel XSS denetimi yeni sayfayı kapsar.
