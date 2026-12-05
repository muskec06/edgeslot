# 05 — Gerçek init altında kurulum (systemd, OpenRC)

**Amaç:** install.sh'nin edgeslotd ve edgeslot-agent servisleri kapsayıcıda init olmadığı için gerçek
systemd/OpenRC altında hiç denenmedi.

**Oku:** scripts/install.sh, packaging/; scripts/vm_run.sh.

**Yapılacaklar**
- Debian (systemd) ve Alpine (OpenRC) kök dosya sistemli ARM VM; install.sh `--repo` ile kurulum,
  yeniden başlatmadan sonra iki servis ayakta, ajan bir güncelleme alıyor, kaldırma temiz.

**Bitti sayılır:** iki init altında senaryo yeşil, sonuç results/'ta.

**Kapsam dışı:** Paket yöneticisi paketleri (.deb/.apk).
