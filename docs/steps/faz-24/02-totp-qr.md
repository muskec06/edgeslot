# 02 — TOTP kurulumunda QR kod

**Amaç:** İki aşamalı giriş kurulumu telefon kamerasıyla yapılabilsin (şu an yalnız anahtar ve otpauth metni).

**Oku:** crates/edgeslot-fleet/web/app.js (`accountView.twoFactor`), D-167.

**Yapılacaklar**
- Bağımlılıksız QR kodlayıcı (bayt kipi, hata düzeltme M, sürüm 1–10) panel JS'inde; SVG olarak çizilir (CSP değişmez).
- Birim testi: bilinen girdiler için modül matrisi (Node ile koşan küçük test, check.sh'a eklenir).
- Anahtar metni yedek olarak kalır.

**Kapsam dışı:** WebAuthn/geçiş anahtarları.

**Bitti sayılır:** Üretilen QR bir çözücüyle (ör. zbarimg varsa, yoksa referans vektörler) aynı otpauth adresini verir; panel ekran görüntüsü.
