# 03 — Kullanıcı belgeleri ve ölçüm tablosu

**Amaç:** Yeni bir kullanıcı README'den 10 dakikada ilk eklentisini çalıştırabilsin.

**Oku:** README.md, docs/PACKAGE.md, docs/PROTOCOL.md, results/ son kapı dosyaları.

**Yapılacaklar**
- README: ne / ne değil, hızlı başlangıç, mimari çizimi, ölçüm tablosu (her satırda makine etiketi:
  "x86 geliştirme makinesi", "qemu VM, emülasyon"; kart satırları "ölçülmedi").
- docs/MANIFEST.md (alan başvurusu), docs/PLUGINS.md (Rust/C/Python eklenti yazma, örneklerle).
- Belgelerdeki komutlar test edilir: `scripts/doc_check.py` kod bloklarındaki `edgeslotd` komutlarını
  geçici klasörde koşturur.

**Bitti sayılır:** doc_check check'te; README'deki her sayının kaynağı results/ dosyası.

**Kapsam dışı:** Web sitesi, çeviri.
