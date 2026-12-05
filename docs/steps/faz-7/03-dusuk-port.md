# 03 — 1024 altı port

**Amaç:** caddy, traefik, coredns, nginx 80/53'te dinliyor; çalışma zamanı eklentiye yetki vermiyor (D-089).

**Oku:** crates/edgeslotd/src/sandbox.rs, supervisor.rs; docs/MANIFEST.md; D-089.

**Yapılacaklar**
- Seçenekleri ölç ve karar ver: (a) manifestte `[needs] bind_low_ports = true` → yalnız
  CAP_NET_BIND_SERVICE (ambient), (b) `net = "open"` için yönlendirme yok, import'ta yüksek porta
  çevirme önerisi, (c) systemd soket aktivasyonu tarzı: çalışma zamanı portu açar, fd'yi geçirir
  (yetki = fd ilkesine en uygun).
- Seçilen yol + test (port açılıyor, başka yetki yok); import imaj portunu buna göre yazar.

**Bitti sayılır:** 80'de dinleyen imaj değişikliksiz çalışıyor; karar DECISIONS'ta.

**Kapsam dışı:** UDP dışındaki ağ yetkileri.
