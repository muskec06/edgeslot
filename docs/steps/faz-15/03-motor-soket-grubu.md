# 03 — Motor soketi grubu (kurulum)

**Amaç:** D-124'te soketin kendi modu operatöre kaldı; tarama 666 yapıyor. Gerçek kurulumda podman.socket root:root 0660.

**Oku:** scripts/install.sh; scripts/test_install_sh.sh; D-124.

**Yapılacaklar**
- install.sh `--engine-group` (isteğe bağlı): `edgeslot-engine` grubu ve podman.socket drop-in (`SocketGroup=`, `SocketMode=0660`); kaldırmada geri alınır.
- Tarama ve kapı 666 yerine bu yolu kullanır.

**Bitti sayılır:** test_install_sh.sh drop-in'i doğruluyor; survey `--container` soket 0660 + grup ile grafana/node-red çalışıyor (x86).

**Kapsam dışı:** rootless podman, docker motoru.
