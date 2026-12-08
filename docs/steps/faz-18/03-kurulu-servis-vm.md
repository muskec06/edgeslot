# 03 — install.sh ile kurulan serviste sınır (VM)

**Amaç:** 02'nin birimiyle gerçek systemd'de, elle `systemd-run` olmadan, eklenti cgroup'unda `memory.max`/`cpu.max`.

**Oku:** scripts/native_limits_check.py; scripts/install.sh.

**Yapılacaklar**
- `scripts/service_limits_check.py`: aarch64 sürüm dosyalarıyla `install.sh` (yerel `--from`), sınırlı bir eklenti kurulur, `systemctl start edgeslotd`, cgroup değerleri ve OOM yeniden başlatma okunur, sonra `--uninstall --purge`.
- Yalnız systemd'li makinede (VM); başka yerde "ölçülmedi".

**Bitti sayılır:** Betik var; x86'da nedenini yazıyor.

**Kapsam dışı:** Kart (D-049).
