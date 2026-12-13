# 03 — İçe aktarma ayrıntısı ve karar arşivi

**Amaç:** faz-31/04 ile CSV içe aktarma tek `device.bulk` olayı oldu; cihaz başına yeni değerler olay kaydında yok (D-206 açığı). Ayrıca DECISIONS.md 200 satıra yaklaştı (60 satır kuralı).

**Oku:** crates/edgeslot-fleet/src/groups.rs (`bulk_labels`, `event_view`), store.rs (`Event`), docs/DECISIONS.md.

**Yapılacaklar**
- `device.bulk` olayına isteğe bağlı `changes` alanı: içe aktarmada cihaz başına yalnız değişen anahtarlar (`id: {k: v}`), zincir hash'ine dahil; liste görünümünde sayı, dışa aktarmada tam.
- Cihaz sayfası o cihazın satırını gösterir ("team: ops → field").
- Boyut sınırı: olay satırı en çok 1 MB; aşan içe aktarma birden çok olaya bölünür.
- DECISIONS.md: değişmiş kararlar ve Faz 0–20 kararları docs/history/decisions-archive.md'ye; dosya ≤ 60 satır hedefi (kural), kalan kararlar tek satır.
- Test: 3 satırlık içe aktarma → olayda 3 değişiklik; cihaz sayfası; `verify-events` geçer.

**Kapsam dışı:** Eski olayları yeniden yazmak.

**Bitti sayılır:** Testler yeşil; DECISIONS.md kurala uygun.
