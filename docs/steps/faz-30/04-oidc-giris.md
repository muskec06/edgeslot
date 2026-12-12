# 04 — OIDC ile panel girişi (SSO)

**Amaç:** Kurumsal alıcı panel girişini kendi kimlik sağlayıcısına (Azure AD, Google, Keycloak) bağlamak ister; yerel kullanıcılar yedek kalır.

**Oku:** crates/edgeslot-fleet/src/{users.rs (oturum, `session_caller`), api.rs (oturum çerezi), totp.rs}, docs/SECURITY.md.

**Yapılacaklar**
- `serve --oidc-issuer URL --oidc-client-id ID` (gizli değer dosyadan); yetkilendirme kodu + PKCE; ID belirtecinin imzası (JWKS, RS256/ES256), `iss`, `aud`, `exp`, `nonce` doğrulanır.
- Rol ve kapsam eşleme: talep (`groups`) → rol/kapsam tablosu yapılandırmada; eşleşme yoksa giriş reddedilir.
- Test: yerel sahte IdP (test içinde) ile giriş, sahte imza, süresi geçmiş belirteç, yanlış `aud`.
- Yeni bağımlılık gerekiyorsa (RSA doğrulama) gerekçesiyle DECISIONS'a.

**Kapsam dışı:** SAML, SCIM ile kullanıcı eşitleme, gerçek bir IdP hesabı (dış hizmet: kullanıcıya sorulur).

**Bitti sayılır:** Testler yeşil; sahte IdP ile panel girişi Playwright'ta.
