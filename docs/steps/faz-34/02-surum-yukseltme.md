# 02 — Sürüm yükseltme ve geri dönüş

**Amaç:** Müşteri yeni sürüme geçerken veri klasörü (kayıtlar, olay zinciri, history.bin biçim 1–4, dondurulmuş raporlar) kaybolmamalı; eski ikiliye dönüşte sessiz bozulma olmamalı.

**Oku:** crates/edgeslot-fleet/src/store.rs (yükleme), history.rs (`FORMAT`), backup.rs.

**Yapılacaklar**
- Veri klasörüne şema sürümü (tek dosya); yeni ikili eskiyi okur ve yükseltir, eski ikili daha yeni klasörü açık hata ile reddeder (yazmadan).
- Yükseltmeden önce otomatik yedek (mevcut yedek biçimi) ve günlükte yolu.
- Test: eski bir commit'in (Faz 30 kapısı) demo veri klasörü betikle üretilir, yeni sunucu açar; zincir `verify-events` geçer, sayılar aynı.
- FLEET.md "Upgrading" bölümü.

**Kapsam dışı:** Çevrimiçi (kesintisiz) yükseltme, çoklu sunucu.

**Bitti sayılır:** Yükseltme ve ret testleri yeşil; sonuç results/'a.
