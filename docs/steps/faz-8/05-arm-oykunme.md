# 05 — İçe aktarılan imajlar ARM'da (öykünme)

**Amaç:** İçe aktarma ölçümleri yalnız x86_64. Kart yok (D-049); armv7/aarch64 imajlarını qemu-user
(veya Faz 4 sanal kartı) altında koşturup PT_INTERP yaması, `exec_files`, `${ARCH}` exec ve `[init]`'in
ARM'da da çalıştığını görmek.

**Oku:** scripts/import_batch.py; scripts/emu_gate.sh; docs/steps/faz-4 sanal kart notları.

**Yapılacaklar**
- import_batch'e `--arch armv7|aarch64` + öykünmeli çalıştırma; en az nats, mosquitto, redis, postgres.
- Sonuç "öykünme" diye etiketli; kart sayısı yazılmaz.

**Bitti sayılır:** 4 imaj ARM öykünmesinde çalışıyor ya da nedeni yazılı.

**Kapsam dışı:** Gerçek kart ölçümü.
