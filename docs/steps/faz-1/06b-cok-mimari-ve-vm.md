# 06b — Çok mimari ve ARM VM (kartsız kanıt)

**Amaç:** Kart yokken (D-045) çalışma zamanını gerçek ARM çekirdeğinde ve dört ABI'de
(aarch64, armv7, x86_64, i686) sınamak; Edgeslot'u yalnız mini kart değil, her Linux
mimarisinde konteyner benzeri çalışma zamanı olarak değerlendirmek (D-046).

**Oku:** crates/edgeslotd/src/sandbox.rs (seccomp kısmı); scripts/check.sh.

**Yapılacaklar**
- x86_64 ve i686 musl statik derlemeleri; i686 test paketi check'te (x86_64 çekirdeğinde yerel).
- seccomp süzgeci ABI başına bölüm: eklenti çalışma zamanından farklı ABI'de olabilir
  (i386 eklenti/x86_64 çalışma zamanı, arm/aarch64). Tablolar libc kaynağından üretilir.
- `scripts/vm_run.sh <armv7|aarch64>`: qemu-system + Debian 11 5.10 çekirdeği, 512 MB; testler,
  `features`, hızlı ölçüm. Sonuç `results/<tarih>-qemu-system-<arch>-vm.json` (kart değil).

**Bitti sayılır:** check'te 4 mimari; iki VM koşusu repoda; VM'de kalan hatalar açıklanmış.

**Kapsam dışı:** Çok mimarili imaj/paket biçimi (Faz 2), kart ölçümü.
