# 02 — Servis biriminde cgroup devri

**Amaç:** faz-17/05: sınırlar yalnız devredilmiş cgroup v2'de uygulanıyor; install.sh'nin edgeslotd.service birimi `Delegate=yes` vermiyor, kurulu kartta sınırlar RLIMIT_DATA'ya düşer.

**Oku:** scripts/install.sh (systemd birimi), crates/edgeslotd/src/limits.rs (`setup_cgroup`), scripts/test_install_sh.sh.

**Yapılacaklar**
- Birime `Delegate=memory cpu` (veya `yes`); OpenRC/sysvinit yolunda not.
- test_install_sh.sh: birimde Delegate satırı.
- `edgeslotd features` sınır kipini (cgroup/rlimit + neden) yazsın, yoksa ekle.

**Bitti sayılır:** Test geçiyor; README/MANIFEST'te anlatılı.

**Kapsam dışı:** Kök olmayan (user) systemd birimi.
