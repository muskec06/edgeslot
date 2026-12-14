# 03 — Yayın öncesi güvenlik gözden geçirmesi

**Amaç:** Faz 26–33'te eklenen yüzeyler (OIDC, kapsamlı roller ve raporlar, dondurulmuş dosyalar, fark uç noktası, webhook'lar, oturum yönetimi) yayından önce tehdit modeline karşı denetlenmeli.

**Oku:** docs/SECURITY.md (Attackers, denetim bölümleri), scripts/audit_deps.py, scripts/panel_xss_check.py.

**Yapılacaklar**
- Her yeni uç nokta için kapsam/rol tablosu; kapsamlı belirteçle tüm GET yollarının taranması (izin verilmeyen 403/404, sızıntı yok) betikle.
- Panel XSS denetimi yeni sayfalarda (fark, saha raporu, cihaz listesi) kötü etiket/ad değerleriyle.
- Bağımlılık denetimi (audit_deps.py) ve `unsafe` sayımı; bulunanlar düzeltilir.
- SECURITY.md güncellenir: yeni varlıklar (dondurulmuş raporlar), denetim sonucu.

**Kapsam dışı:** Dış sızma testi, sertifikasyon.

**Bitti sayılır:** Tarama betiği yeşil; bulgu kalmadı veya açıkça yazıldı.
