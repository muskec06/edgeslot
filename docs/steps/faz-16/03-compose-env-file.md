# 03 — Compose `env_file` ve `user`

**Amaç:** Saha compose dosyalarında sık geçen ama "not mapped" notu düşen iki anahtar.

**Oku:** crates/edgeslot-tool/src/compose.rs (`handled`, `QUIET`); import.rs `Options.env`.

**Yapılacaklar**
- `env_file` (tek/liste, compose klasörüne göre): satırlar `environment`'tan önce env'e girer; `#` yorum ve boş satır atlanır.
- `user: "uid[:gid]"`: yerel yolda manifestin kullanıcı alanına, container yolunda `User`'a; ad verilirse not.
- Test: env_file + environment önceliği; user sayısal/ad.

**Bitti sayılır:** Testler geçiyor; DOCKER.md tablosunda iki satır.

**Kapsam dışı:** `secrets`, `configs` (bağlı dosya olarak D-125 zaten taşıyor).
