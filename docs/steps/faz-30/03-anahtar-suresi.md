# 03 — API anahtarı süresi ve döndürme

**Amaç:** API anahtarları süresiz; kurumsal güvenlik politikası süre sonu ve döndürme ister.

**Oku:** crates/edgeslot-fleet/src/{store.rs (`Token`), api.rs (anahtar doğrulama), users.rs (`tokens` yolları)}, main.rs (`admin token`).

**Yapılacaklar**
- `Token.expires` (0 = süresiz); `POST /tokens` `{"expires_in_days"}`, CLI `--expires-days`; süresi geçen anahtar 401 `token_expired` ve olay.
- `POST /tokens/<id>/rotate`: yeni gizli değer, eski anahtar isteğe bağlı kısa süre (en çok 24 sa) geçerli kalır.
- Panel: anahtar tablosunda kalan süre, 7 günden az kalanlar vurgulu; yerleşik uyarı `token.expiring`.
- Test: süre sonu, döndürme sonrası eski anahtarın bitişi.

**Kapsam dışı:** Parola süresi politikası, OIDC.

**Bitti sayılır:** Testler yeşil; döndürme gerçek HTTP'de denenmiş.
