# 04 — Tek satırla kurulum

**Amaç:** Bir kartı filoya eklemek tek komut olsun; sunucuyu kurmak da.

**Oku:** docs/FLEET.md (Agent), scripts/ altındaki kurulum betikleri, systemd birimleri (varsa).

**Yapılacaklar**
- `install.sh`: mimariyi bulur, ikilileri (edgeslotd, edgeslot) indirir ve imzasını/özetini doğrular, systemd birimleri kurar (edgeslotd `Delegate=yes` ile cgroup v2 alt ağacı; ajan), kayıt jetonuyla başlatır. Panelin "Enrollment" sayfası bu komutu verir.
- Sunucu: `edgeslot-fleet` systemd birimi, ters vekil örneği (Caddy ile otomatik TLS), yedekleme notu.
- Testler: betik bir kapsayıcıda (systemd yoksa `--no-systemd`) kurar ve ajan kaydolur.

**Kapsam dışı:** paket depoları (deb/rpm), indirme sunucusu barındırma (dış hizmet kararı).

**Bitti sayılır:** Kapsayıcıda tek komutla kayıt; ShellCheck temiz.
