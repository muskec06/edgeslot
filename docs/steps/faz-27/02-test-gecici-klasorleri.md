# 02 — Testlerin geçici klasörleri

**Amaç:** faz-26/01'de disk doldu: edgeslot-tool testleri (`tests/agent.rs` `scratch`, `src/fleet.rs` testleri vb.) `/tmp/es-*` klasörlerini silmiyor; her check yüzlerce MB bırakıyor.

**Oku:** crates/*/tests/*.rs ve `temp_dir()` kullanan test yardımcıları (grep).

**Yapılacaklar**
- Ortak desen: Drop ile silinen geçici klasör (yeni bağımlılık yok); tüm testler buna geçsin.
- check.sh sonunda `/tmp/es-*` sayımı: koşu öncesine göre artış varsa uyarı (FAIL değil).
- Ne kadar yer kazanıldığını ölç (bir check öncesi/sonrası).

**Kapsam dışı:** Testlerin içeriğini değiştirmek.

**Bitti sayılır:** Bir check sonrası yeni `/tmp/es-*` kalmaz (ya da kalanlar listelenir); check yeşil.
