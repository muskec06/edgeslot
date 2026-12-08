# 04 — Compose bellek sınırı

**Amaç:** `mem_limit` / `deploy.resources.limits.memory` küçük kartta önemli; şimdi yok sayılıyor.

**Oku:** compose.rs; MANIFEST.md `[limits]`; container-run `create`.

**Yapılacaklar**
- Bellek değeri (`256m`, `1g`, bayt) → yerel yolda `[limits] memory_mb`, container yolunda HostConfig.Memory.
- `cpus` için not (çalışma zamanında CPU sınırı yok, MANIFEST); değer `--` ile kaybolmaz, nota yazılır.
- Test: iki yazım, iki yol.

**Bitti sayılır:** Test geçiyor; tarama raporunda sınır görünür.

**Kapsam dışı:** CPU sınırı uygulaması.
