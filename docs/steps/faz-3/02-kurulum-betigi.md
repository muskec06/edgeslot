# 02 — Kurulum betiği

**Amaç:** Temiz bir Linux'ta (Debian/Raspberry Pi OS/Alpine benzeri) tek betikle kurulum.

**Oku:** packaging/edgeslotd.service, 01'in dist/ düzeni.

**Yapılacaklar**
- `install.sh`: mimariyi seçer, ikiliyi SHA256SUMS ile doğrular, çalışma zamanını
  `/var/lib/edgeslot/runtime`'a `install` ile kurar, güvenilen anahtarı `/etc/edgeslot/trusted`'a
  koyar, systemd varsa servisi, yoksa (busybox/OpenRC) basit init betiğini kurar. Yerel dist/ klasöründen
  veya verilen URL'den çalışır (URL kararı 05'te).
- Kaldırma (`--uninstall`) ve yeniden kurulumda yapılandırmayı koruma.
- Test: qemu-system VM'de (armv7, aarch64) temiz kökte kurulum → örnek zincir çalışır → kaldırma.

**Bitti sayılır:** VM testleri yeşil (emülasyon); x86_64'te de geçer.

**Kapsam dışı:** Paket depoları (deb/apk), uzaktan güncelleme (Faz 4).
