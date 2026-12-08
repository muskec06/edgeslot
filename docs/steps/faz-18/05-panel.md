# 05 — Web paneli (ilk sürüm)

**Amaç:** Yatırımcıya ve müşteriye gösterilebilir, profesyonel görünümlü panel; sunucu ikilisine gömülü (npm derlemesi yok, D-137).

**Oku:** docs/FLEET.md (operatör API).

**Yapılacaklar**
- crates/edgeslot-fleet/web/: index.html, app.css, app.js (tek sayfa, hash yönlendirme, ES modülleri yok gerekirse); `include_str!` ile gömülü; önbellek başlıkları.
- Görünüm: koyu/açık tema, kenar çubuğu, KPI kartları (cihaz, çevrimiçi %, sorunlu eklenti, sürüm sayısı), çevrimiçi zaman çizelgesi ve sürüm dağılımı (SVG, el yazımı), son olaylar akışı.
- Cihazlar: arama/filtre (durum, etiket, arch, sürüm), tablo; cihaz ayrıntısı: eklentiler, yeniden başlatma, bellek, olaylar, etiket düzenleme, iptal.
- Kayıt jetonları sayfası: üret, kopyala, tek satır kurulum komutu.
- Giriş: operatör jetonu (oturum çerezi, HttpOnly, SameSite=Strict); CSP başlığı.
- Playwright ile ekran görüntüsü betiği (scripts/panel_shots.py), docs/img/'ye değil results/'a.

**Bitti sayılır:** Ekran görüntüleri alınmış; panel 20 cihazlı sahte verilerle akıcı; check.sh'de API testleri.

**Kapsam dışı:** Dağıtım ve config sayfaları (Faz 19).
