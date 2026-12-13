# 04b — OIDC ile giriş: panel

**Amaç:** 04a'daki SSO girişini panelde kullanılır kılmak.

**Oku:** crates/edgeslot-fleet/web/app.js (giriş ekranı, Users & access), src/oidc.rs.

**Yapılacaklar**
- `/info` (oturumsuz) SSO açık mı söyler; giriş ekranında "Sign in with <ad>" düğmesi.
- Users & access: SSO kullanıcıları işaretli (parola/2FA düğmeleri yok), son eşleşen rol/kapsam.
- Hata sayfası (eşleşme yok, süre geçti) panel biçiminde.
- Playwright: sahte IdP (betik içinde küçük HTTP sunucusu) ile panelden giriş.
- FLEET.md ve SECURITY.md: SSO bölümü.

**Kapsam dışı:** ES256, SAML, SCIM.

**Bitti sayılır:** Playwright ile SSO girişi ekran görüntüsünde; testler yeşil.
