# 02 — Container yolunda seri aygıt

**Amaç:** zigbee2mqtt gibi yorumlanan imajlar hem podman yolunu hem seri aygıtı ister; D-122 bunu reddediyor (Faz 14'te çalışmayan tek servis).

**Oku:** import.rs `container_package` (serial reddi); container-run `create` (HostConfig); D-122.

**Yapılacaklar**
- Container paketi `[needs] serial = [{ path, at }]` bildirir; container-run `--device <host>:<at>` ile HostConfig.Devices'a geçirir (motor kök, konak düğümünü kendisi açar).
- Manifestte bildirilmeyen aygıt geçmez (çalışma zamanı denetler); test sahte motorla, pty ile.

**Bitti sayılır:** Compose'tan `devices`'lı yorumlanan servis container paketi oluyor; sahte motor Devices'ı alıyor (test); podman ile pty uçtan uca (x86).

**Kapsam dışı:** Gerçek USB adaptör (kart yok, D-049).
