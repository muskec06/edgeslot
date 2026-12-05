# 05a — Kendini /proc/self/exe ile bulan programlar

**Amaç:** postgres musl yükleyiciyle çalışınca `/proc/self/exe` yükleyiciyi gösteriyor, kendini bulamıyor.
Aynı sorun yolunu buradan çıkaran her dinamik programda var.

**Oku:** crates/edgeslot-tool/src/import.rs (Musl/Glibc kolu); results/2026-12-05-import-batch.json.

**Yapılacaklar**
- Seçenekleri dene: PT_INTERP'i kurulumda (çalışma zamanı, `${SLOT_DIR}` bilinince) mutlak yola yamalamak
  (ikiliyi kopyalayıp yamalayan, imza zincirini bozmayan yöntem), ya da programı doğrudan exec edip
  `LD_LIBRARY_PATH` ile; hangisinin sandbox ve imza ilkelerine uyduğunu ölç.
- postgres ve en az bir glibc programıyla doğrula.

**Bitti sayılır:** postgres kendini buluyor ("could not locate my own executable path" yok); musl/glibc imajları gerilemiyor; karar DECISIONS'ta. (5432 için kurulum ağacı ve initdb: 05b.)

**Kapsam dışı:** glibc < 2.33.
