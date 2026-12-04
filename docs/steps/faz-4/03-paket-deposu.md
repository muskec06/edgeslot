# 03 — Paket deposu (merkezi paket yükleme)

**Amaç:** Cihazların paketleri adla merkezi bir depodan kurabilmesi.

**Oku:** docs/PACKAGE.md, crates/edgeslotd/src/{package,install,sign}.rs, D-067.

**Yapılacaklar**
- Depo biçimi: statik dosyalar (herhangi bir HTTP sunucusu veya klasör): imzalı `index.json`
  (ad, sürüm, mimari, boyut, sha256, dosya yolu, kanal). İmza Ed25519, mevcut anahtar düzeni.
- Yeni `edgeslot` araç ikilisi (ayrı crate): `edgeslot repo add <klasör>` (paketleri dizine ekler, imzalar),
  `edgeslot fetch <ad>[@sürüm] --repo <url>` (indirir, önbellek, yarıda kalanı sürdürür), sonra `edgeslotd install`.
  http:// ve file://; https gerekirse bağımlılık yalnız araçta (DECISIONS'a).
- Bozuk/eski dizin, sahte paket, yarıda kesilen indirme reddedilir; testli.
- Test: yerel HTTP sunucusu + ayrı köklerde birkaç x86 "cihaz".

**Bitti sayılır:** Depodan adla kurulum uçtan uca; ret durumları testli; belge (docs/REPO.md).

**Kapsam dışı:** OCI (04), otomatik güncelleme (05).
