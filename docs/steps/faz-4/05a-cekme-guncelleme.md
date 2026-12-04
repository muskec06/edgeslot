# 05a — Çekmeyle güncelleme ajanı (ajan, terfi denetimi, 20 cihaz)

**Amaç:** Cihazın depodan kendi kanalındaki yeni sürümleri kendiliğinden kurması; kötü sürümün yayılmaması.

**Oku:** 03/04; docs/PACKAGE.md (geri alma, runtime güncellemesi), crates/edgeslotd/src/supervisor.rs.

**Yapılacaklar**
- `edgeslot agent --repo <url> --channel stable|canary --every <s>`: hedef sürümleri dizinden okur, eksikleri
  indirip `install` eder; sonuç (`update.json`) yerel durum dosyasına ve isteğe bağlı depoya (dosya yükleme) yazılır.
- Aşamalı yayılım: sürüm önce canary kanalında; canary cihazlarında geri alma görülürse dizin aracı sürümü
  stable'a terfi ettirmez (`edgeslot repo promote` kontrolü).
- Test: 20 sanal x86 cihaz (ayrı kök + ayrı edgeslotd) + 1 VM; iyi sürüm yayılır, kötü sürüm canary'de kalır,
  çalışma zamanı güncellemesi de bu yoldan.

**Bitti sayılır:** 20 cihazlı senaryo testli ve ölçülü (yayılma süresi, ağ trafiği, cihaz başı bellek).

**Kapsam dışı:** Web panel, ücretli katman, cihaz kimliği/kayıt sunucusu (ertelenen filo taslağı).

**Bölünme:** 05a = ajan, raporlar, `promote --reports`, 20 sanal x86 cihaz senaryosu. VM cihazı ve kurulum entegrasyonu 05b'de.
