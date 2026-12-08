# 03 — Compose `secrets` ve `configs` (dosya)

**Amaç:** Dosyadan gelen `secrets`/`configs` saha dosyalarında var; şimdi "not mapped".

**Oku:** compose.rs `volume`, `Service.binds`, `config`; D-125.

**Yapılacaklar**
- Üst düzey `secrets:`/`configs:` `file:` girdileri; servisteki kısa (`- name`) ve uzun (`source`, `target`) biçim → `/run/secrets/<ad>` / `/<ad>` hedefli salt okunur bağ (container yolunda D-125 `--seed`, yerel yolda config dosyası kuralı).
- `external`/`environment` kaynakları not.
- Test: iki biçim, iki yol.

**Bitti sayılır:** Test geçiyor; DOCKER.md tablosunda satır.

**Kapsam dışı:** Swarm'a özgü alanlar (uid/gid/mode not).
