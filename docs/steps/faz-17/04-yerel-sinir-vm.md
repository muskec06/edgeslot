# 04 — Yerel yolda `[limits]` gerçek cgroup v2'de

**Amaç:** Compose bellek sınırı yerel yolda `[limits] memory_mb` oluyor; gerçek cgroup v2'de (VM) uygulandığı ölçülmedi.

**Oku:** crates/edgeslotd/src/limits.rs; scripts/compose_limits_check.py.

**Yapılacaklar**
- `scripts/native_limits_check.py`: yerel bir eklenti (testee veya mosquitto) `mem_limit`/`cpus` ile; çalışırken eklentinin cgroup'unda `memory.max`, `cpu.max`; sınırı aşan eklenti öldürülüp yeniden başlatılıyor mu.
- cgroup yoksa (geliştirme kapsayıcısı v1) "ölçülmedi" + neden.

**Bitti sayılır:** Betik x86'da çalışıyor (ölçemiyorsa nedenini yazıyor).

**Kapsam dışı:** Kart (D-049).
