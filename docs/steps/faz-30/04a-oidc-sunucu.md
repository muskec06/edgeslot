# 04a — OIDC ile giriş: sunucu

**Amaç:** Kurumsal alıcı panel girişini kendi kimlik sağlayıcısına (Azure AD, Google, Keycloak) bağlamak ister; yerel kullanıcılar yedek kalır. (04 bölündü: 04a sunucu, 04b panel.)

**Oku:** crates/edgeslot-fleet/src/{users.rs (oturum, `session_caller`, `user_login`), api.rs (oturum çerezi)}, edgeslot-tool http.rs (`request`).

**Yapılacaklar**
- `serve --oidc-issuer URL --oidc-client-id ID --oidc-secret-file F --oidc-map FILE`; keşif belgesi, JWKS.
- Yetkilendirme kodu + PKCE (S256), `state`, `nonce` (bellekte, 10 dk).
- ID belirteci: RS256 imzası (bağımlılıksız doğrulama), `iss`, `aud`, `exp`, `iat`, `nonce`.
- Eşleme dosyası: talep (ör. `groups`) değeri → rol + kapsam; ilk eşleşen; eşleşme yoksa giriş reddi.
- SSO kullanıcısı yerel `User` kaydı (`sso`), parolayla girilemez; aynı adlı yerel kullanıcı varsa red.
- Test: test içinde sahte IdP (keşif, JWKS, token uç noktası) ile tam akış; sahte imza, süresi geçmiş, yanlış `aud`, yanlış `nonce`.

**Kapsam dışı:** Panel düğmesi ve Playwright (04b), ES256, SAML, SCIM, gerçek IdP hesabı (dış hizmet).

**Bitti sayılır:** Testler yeşil; sahte IdP ile `/oidc/start` → `/oidc/callback` oturum açar.
