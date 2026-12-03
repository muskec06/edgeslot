# 01 — Proje iskeleti

**Amaç:** Tek komutla kurulan, denetlenen ve ARM için de derlenen boş ama çalışan depo.

**Oku:** CLAUDE.md "Komutlar" ve "Donanım kuralı".

**Yapılacaklar**
- Cargo workspace: `crates/edgeslotd` (ikili), `crates/edgeslot-proto` (mesaj tipleri), `crates/edgeslot-sdk`, `crates/edgeslot-bench`, `examples/`.
- `scripts/setup.sh`: rustup hedefleri (aarch64-unknown-linux-musl, armv7-unknown-linux-musleabihf), bağlayıcı ayarı (cargo-zigbuild ya da cross; hangisi bulutta çalışıyorsa → DECISIONS).
- `scripts/check.sh`: fmt --check, clippy -D warnings, test, aarch64 release derlemesi; tam log /tmp, ekrana özet/hata; son satır `check: OK|FAIL`.
- qemu-user kurulabiliyorsa ARM ikilisi için `--version` duman testi; kurulamıyorsa atla ve not et.
- GitHub Actions: check.sh. `LICENSE` (Apache-2.0), İngilizce kısa `README.md`.

**Bitti sayılır:** `bash scripts/setup.sh && bash scripts/check.sh` temiz; aarch64 ikilisi üretiliyor; CI yeşil; push.

**Kapsam dışı:** Her türlü çalışma zamanı mantığı (02+).
