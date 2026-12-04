# 01 — Sürüm derlemesi (4 mimari, imzalı)

**Amaç:** Tek komutla yayımlanabilir dosyalar: 4 mimari statik edgeslotd, çalışma zamanı `.slot`'u,
örnek eklenti paketleri, SHA256SUMS; tekrar üretilebilir.

**Oku:** scripts/check.sh (pack4), docs/PACKAGE.md.

**Yapılacaklar**
- `scripts/release.sh <sürüm> --key <anahtar>`: aarch64/armv7/x86_64/i686 musl derleme → `dist/`:
  `edgeslotd-<sürüm>-<arch>` ikilileri, `edgeslotd-<sürüm>.slot` (imzalı), örnek eklenti `.slot`'ları, SHA256SUMS.
- Tekrar üretilebilirlik: iki derleme bayt bayt aynı mı (fark varsa nedeni belgelenir).
- Bağımlılık lisans listesi (`dist/THIRD_PARTY.md`, cargo metadata'dan, ağsız).

**Bitti sayılır:** `release.sh` check'te kuru koşuyla (geçici anahtar) sınanır; çıktı boyutları devir notunda.

**Kapsam dışı:** Dosyaları bir yere yüklemek (dış hizmet kararı, 05).
