# 03a — Atomik kurulum ve sürüm dizinleri

**Amaç:** Elektrik kesilse bile eklenti ya eski ya yeni sürümde kalsın, yarım kalmasın.

**Oku:** crates/edgeslotd/src/package.rs, docs/PACKAGE.md.

**Yapılacaklar**
- Düzen: `<kök>/<ad>/<sürüm>/` + `current` (ve `previous`) sembolik bağı; değişim `rename(2)` ile.
- `edgeslotd install <paket>`: doğrula → geçici dizine aç → fsync → rename → bağı çevir.
- Açılışta ve kurulumdan önce kurtarma (yarım kalanları temizle).
- Kesinti testi: kurulumun her adımında süreci öldür (SIGKILL) → kurtarma sonrası tutarlı durum.

**Bitti sayılır:** Kesinti testleri yeşil; eski sürüm dizinleri sınırlı sayıda tutulur (current + previous).

**Kapsam dışı:** Çalışan daemon'un yeni sürümü görüp eklentiyi yeniden başlatması (03b); sağlık kontrolü ve geri alma (04).
