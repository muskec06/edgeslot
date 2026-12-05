# 05b — postgres: kurulum ağacı ve ilk açılış

**Amaç:** 05a'dan sonra postgres kendini buluyor, ama `/usr/local/lib/postgresql` (eklenti .so'ları,
mimariye bağlı) ve `/usr/local/share/postgresql` (saat dilimi, sql) ağacını derlenmiş mutlak yolda
arıyor; boş PGDATA'yı imajın giriş betiğindeki `initdb` dolduruyordu (import betiği atıyor).

**Oku:** crates/edgeslot-tool/src/import.rs (Musl/Glibc kolu, `copy_tree`); D-094; results/2026-12-05-import-batch-selfexe.json.

**Yapılacaklar**
- Göreli kurulum: postgres yolları `bin` klasörüne göre hesaplar; exec'i `.../bin/` altında,
  lib/share'i yanında tutan paket düzeni (ör. `arch/<arch>/usr/local/{bin,lib}` + `files/.../share`) ya da
  manifestte exec için `${ARCH}`; seçimi ölç.
- İlk açılış: boş veri klasöründe bir kez çalışan komut (manifest `init`?) — ürün kararı mı, değerlendir.

**Bitti sayılır:** postgres değişikliksiz başlıyor ve 5432'yi açıyor; karar DECISIONS'ta.

**Kapsam dışı:** glibc < 2.33; giriş betiklerinin genel çevirisi.
