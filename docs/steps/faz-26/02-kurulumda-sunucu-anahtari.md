# 02 — Kurulum satırında sunucu anahtarı

**Amaç:** faz-25/01 kalıntı riski: `--server-key` verilmezse ajan ilk yanıta güvenir (TOFU). Panelin ürettiği kurulum satırı anahtarı taşırsa TOFU pratikte kapanır.

**Oku:** crates/edgeslot-fleet/src/devices.rs (enroll-tokens), web/app.js (kurulum satırı), scripts/install.sh.

**Yapılacaklar**
- `GET /api/v1/enroll-tokens` / jeton oluşturma yanıtına sunucu imza anahtarı (açık anahtar) eklensin.
- Panel kurulum satırına `--server-key <anahtar>` koysun; kopyala düğmesi aynı satırı versin.
- Uçtan uca test: anahtarlı kurulum yanlış anahtarlı sunucuyu reddeder.

**Kapsam dışı:** Anahtar döndürme (rotation).

**Bitti sayılır:** Test yeşil; FLEET.md ve SECURITY.md güncel.
