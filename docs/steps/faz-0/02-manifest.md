# 02 — Manifest

**Amaç:** Eklentinin ne istediğini çalıştırmadan önce bildirdiği tek dosya.

**Oku:** docs/PROJECT.md §5 (grep "Manifest").

**Yapılacaklar**
- `slot.toml` şeması (serde): name, version, exec, args, `limits` (memory_mb, cpu_percent), `needs` (serial yolu+baud, i2c veri yolu+adresler, gpio hat listesi, net: none|local|open), `publish`/`subscribe` konuları (ad, kayıt boyutu).
- Doğrulama: bilinmeyen alan hata; çakışan kaynak (aynı seri portu iki eklenti) hata; yayıncısı olmayan abone uyarı.
- `edgeslotd check <klasör>`: manifestleri doğrular, okunur özet basar.
- Testler: geçerli/geçersiz örnekler; hata iletileri dosya ve alan adını söyler.

**Bitti sayılır:** check temiz; örnek manifestler doğrulanıyor; push.

**Kapsam dışı:** Eklenti çalıştırma (03), kaynakların açılması (05).
