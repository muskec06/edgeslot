# 01 — `.slot` paket biçimi (çok mimarili)

**Amaç:** Bir eklentiyi tek dosyada dağıtmak; aynı paket her mimaride (aarch64, armv7, x86_64,
i686) doğru ikiliyi seçsin (D-046) — konteyner imajının hafif karşılığı.

**Oku:** docs/DECISIONS.md D-046; crates/edgeslotd/src/manifest.rs.

**Yapılacaklar**
- Biçim: sıkıştırmasız tar (std ile okunur) + `slot.toml` + `bin/<arch>/<exec>` + içerik özeti
  (SHA-256, dosya başına). Biçim belgesi docs/PACKAGE.md (≤60 satır).
- `edgeslotd pack <klasör> --arch ...` ve `edgeslotd inspect <paket>`.
- Kötü paketler: yol kaçışı (`../`), sembolik bağ, fazla büyük dosya → ret; bulandırma testi.

**Bitti sayılır:** Örnek zincir paketlenir, 4 mimari için açılır; testler yeşil.

**Kapsam dışı:** İmza (02), kurulum (03).
