# 04 — Bakım pencereleri

**Amaç:** Endüstriyel sahada güncelleme yalnız izin verilen saatlerde olsun: yayınlar ve uzaktan yapılandırma bir cihaza ancak onun bakım penceresinde uygulanır.

**Oku:** crates/edgeslot-fleet/src/rollouts.rs, configs.rs, groups.rs (etiket seçicileri), docs/FLEET.md.

**Yapılacaklar**
- Pencere kaydı: etiket seçicisi + haftalık saat aralıkları + saat dilimi farkı (sabit UTC ofseti; tz veritabanı yok).
- Yayın adımı pencere dışındaki hedefi "pencere bekliyor" diye atlar (başarısızlık sayılmaz); panelde gösterilir; acil yayın için `ignore_windows` (admin).
- API, panel formu, belge.

**Kapsam dışı:** Takvim istisnaları (tatiller).

**Bitti sayılır:** Sahte saatle birim testi (pencere içi/dışı, gece yarısını aşan aralık); ajanlı uçtan uca test.
