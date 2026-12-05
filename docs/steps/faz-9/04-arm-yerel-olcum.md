# 04 — Yerel aarch64'te ölçüm (bulut VM, kart değil)

**Amaç:** Bellek/açılış/gecikme sayıları yalnız x86 ve öykünmede. GitHub arm64 koşucusunda (yalnız depo
public iken, D-101) bench ve Docker karşılaştırması yerel ARM sayısı verir; kart sayısı değildir.

**Oku:** .github/workflows/arm-native.yml; scripts/import_compare.py; crates/edgeslot-bench.

**Yapılacaklar**
- arm-native'e `edgeslot-bench --quick` ve import_compare ekle; sonuçlar "bulut VM aarch64" etiketli.
- Depo private ise adım "ertelendi" olur (ücretli koşucu kullanıcı kararı).

**Bitti sayılır:** Sonuçlar results/'ta, etiketli; ya da erteleme nedeni yazılı.

**Kapsam dışı:** Kart ölçümü.
