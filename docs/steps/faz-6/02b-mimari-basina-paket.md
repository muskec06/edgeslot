# 02b — Mimari başına paket

**Amaç:** 02'nin ölçümü: Go programları sürümler arası parça paylaşmıyor, ama asıl kayıp başka: paket her
mimariyi taşıyor, cihaz diğer ikisini de indiriyor (içe aktarılan imajlarda ~3 kat). Dizin aynı ad+sürüm
için mimari başına ayrı paket tutabilmeli; ajan kendi mimarisininkini almalı.

**Oku:** crates/edgeslot-tool/src/index.rs (`resolve`, `Entry.arches`), repo.rs (`add`), import.rs (`--arch`).

**Yapılacaklar**
- `repo add`: aynı ad+sürüm, kesişmeyen mimari kümeleriyle birden çok paket (yol `pkgs/<ad>-<sürüm>-<arch>.slot`);
  aynı mimari için farklı içerik yine reddedilir. `resolve` cihaz mimarisini taşıyan en dar paketi seçer.
- `edgeslot import --split`: her mimari için ayrı paket.
- Ölçüm: delta_measure çiftleri tek mimarili paketle (indirilen bayt, x86).

**Bitti sayılır:** eski (çok mimarili) dizinler aynen çalışır; tek mimarili yayında indirme ~1/3.

**Kapsam dışı:** Dizin biçiminin geriye uyumsuz değişmesi.
