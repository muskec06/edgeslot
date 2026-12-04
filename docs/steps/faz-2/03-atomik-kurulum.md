# 03 — Atomik kurulum ve sürüm dizinleri

**Amaç:** Elektrik kesilse bile eklenti ya eski ya yeni sürümde kalsın, yarım kalmasın.

**Oku:** crates/edgeslotd/src/supervisor.rs (eklenti yükleme).

**Yapılacaklar**
- Düzen: `<kök>/slots/<ad>/<sürüm>/` + `current` sembolik bağı; değişim `rename(2)` ile.
- `edgeslotd install <paket>`: doğrula → geçici dizine aç → fsync → bağı çevir → çalışan eklentiyi yeniden başlat.
- Kesinti testi: kurulumun her adımında süreci öldür (SIGKILL) → yeniden açılışta tutarlı durum.

**Bitti sayılır:** Kesinti testleri yeşil; eski sürüm dizinleri sınırlı sayıda tutulur.

**Kapsam dışı:** Sağlık kontrolü ve geri alma (04).
