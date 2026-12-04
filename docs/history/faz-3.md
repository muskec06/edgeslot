# Faz 3 devir notları (arşiv)

### faz-3/01-surum-derlemesi — tamam (b586b3f)
- Ne var: scripts/release.sh (`--key`, `--out`, `--targets`, `--repro`), check aşaması `release-dry`, README "Releases"
- Sonraki adımın kullanacağı: dist/ düzeni: `edgeslotd-<v>-<arch>`, `edgeslotd-<v>.slot`, `meter-<v>.slot`, `uplink-<v>.slot`, `modbus-sim-<v>-<arch>`, `<anahtar>.pub`, SHA256SUMS
- Çalıştır: `bash scripts/release.sh --key release.key [--repro]` (~3,5 dk, 4 mimari)
- Ölçüm: aynı makinede iki derleme 16/16 ikili bayt bayt aynı; edgeslotd 906–1039 KB, runtime .slot 3,9 MB, meter 1,7 MB, uplink 2,0 MB; ikililerde ev dizini yolu yok
- Karar: D-058; üçüncü taraf lisansları hepsi izin verici (MIT/Apache/Unicode-3.0), Apache-2.0 ile uyumlu
- Açık/sorun: Başka makinede tekrar üretilebilirlik sınanmadı

### faz-3/02-kurulum-betigi — tamam (17cb409)
- Ne var: scripts/install.sh (`--from`, `--key`, `--prefix`, `--no-service`, `--with-examples`, `--uninstall [--purge]`), scripts/test_install_sh.sh (9 denetim), check `release-dry` içinde, vm_run VM içinde (`installsh_exit`)
- Sonraki adımın kullanacağı: README "Install" bölümü; hızlı başlangıç bu betikle yazılacak
- Çalıştır: `sh scripts/test_install_sh.sh <dist>`
- Ölçüm: x86_64, armv7 VM 128 MB ve aarch64 VM 512 MB'da 9/9 (emülasyon; results/2026-12-04-qemu-system-*-installsh.json). systemd/OpenRC yolu gerçek servis yöneticisinde sınanmadı. Kart: ölçülmedi
- Karar: D-059; install yeniden kurulumda "previous" artık aynı sürümü göstermiyor
- Açık/sorun: aarch64 VM 128 MB ile açılmıyor (kapılarda zaten 512 MB); busybox'ta `install` yok → cp+chmod
