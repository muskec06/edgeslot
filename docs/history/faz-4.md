# Faz 4 devir notları (arşiv)

### faz-4/01-kapsam — tamam (53bc021)
- Ne var: Faz 4 yeniden tanımlandı (D-065..D-068): sanal kart v2, paket deposu, OCI, çekmeyle güncelleme, Docker araştırma + import, kapı; adım dosyaları docs/steps/faz-4/; eski filo taslağı docs/history/faz-4-filo-taslak/
- Sonraki adımın kullanacağı: vm_run.sh (qemu UART → pty; Debian linux-image .deb'den i2c-stub/gpio-mockup)
- Karar: x86_64 ana platform (KVM yok, VM'siz); ağ işleri ayrı `edgeslot` aracında; Docker dönüşümü statik + musl-dinamik
- Açık/sorun: Debian 5.10 armmp çekirdeğinde gpio-mockup/i2c-stub modülü olup olmadığı 02'de doğrulanacak

### faz-4/02-sanal-kart-v2 — tamam (02c9eff)
- Ne var: scripts/vm_devices.sh (Debian 5.10 çekirdek paketi; virt: PCI 16550 + PL061; vexpress-a15: ikinci PL011 + i2c-versatile/i2c-dev; ana makine pty'sinde modbus-sim rtu), crates/edgeslot-bench/src/bin/devcheck.rs (gpio / i2c [nack] / stats)
- Sonraki adımın kullanacağı: devcheck eklentisi; VM'de modül yükleme (kmod insmod initrd'den)
- Çalıştır: `bash scripts/vm_devices.sh armv7 --out f.json` (~3 dk; aarch64 ~2 dk)
- Ölçüm: armv7 2 makine + aarch64 1 makine, 7/7 denetim geçti (results/2026-12-04-qemu-system-*-vm-devices.json; emülasyon). Kart: ölçülmedi
- Karar: i2c-stub/gpio-mockup Debian çekirdeğinde yok → qemu'nun gerçek denetleyicileri (PL061, Versatile I2C + SiI9022, 16550/PL011) kullanıldı; check'e girmez, kapıda koşar
- Açık/sorun: Landlock 5.10'da yok (uyarı); vexpress'te GPIO denetlenmedi (serbest denetleyici yok)
