# 05b — Ajanın kuruluma girmesi + VM cihazı

**Amaç:** `edgeslot` aracı ve ajan servisi yayın/kurulum yoluyla cihaza gelsin; senaryoya bir ARM VM cihaz katılsın.

**Oku:** 05a devir notu; scripts/release.sh, scripts/install.sh, scripts/vm_run.sh, scripts/fleet_sim.py.

**Yapılacaklar**
- release.sh: `edgeslot-<sürüm>-<arch>` düz ikilileri ve SHA256SUMS'a ekle (statik musl, 4 mimari).
- install.sh: `--repo <url> [--channel C]` verilirse `edgeslot` kurulur ve ajan servisi (systemd/OpenRC/yedek döngü) açılır; test_install_sh.sh genişler.
- `edgeslot agent` için örnek servis dosyası (packaging/edgeslot-agent.service).
- fleet_sim.py `--vm armv7`: VM içinde bir cihaz (ana makinedeki HTTP depoya 10.0.2.2 üzerinden), aynı senaryo.

**Bitti sayılır:** install.sh ile kurulan cihaz depodan kendiliğinden güncelleniyor (test); VM cihazı senaryoyu geçiyor (emülasyon).

**Kapsam dışı:** Web panel, cihaz kimliği/kayıt sunucusu, ücretli katman.
