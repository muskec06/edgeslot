# 04 — Blob önbelleği budama

**Amaç:** D-126 önbelleği budanmıyor; küçük kart diskinde sınırsız büyüyemez.

**Oku:** import.rs `blob_cache`, `cache_put`; D-126.

**Yapılacaklar**
- `edgeslot cache prune [--max-mb N] [--older-than D]` (en eski erişilenden siler); import sonrası `EDGESLOT_BLOB_CACHE_MAX_MB` varsa otomatik budama.
- Test: sınır aşılınca en eski blob silinir, kullanılan kalır.

**Bitti sayılır:** Budama testi geçiyor; DOCKER.md'de anlatılı.

**Kapsam dışı:** Paylaşımlı/uzak önbellek.
