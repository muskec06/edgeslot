# 02 — container-run motor soketi izni (aarch64 VM)

**Amaç:** aarch64 VM'de grafana container-run `/run/podman/podman.sock: Permission denied` ile düştü (x86'da çalışıyordu, faz-13/05).

**Oku:** results/2026-12-07-compose-survey-container-aarch64-native.json; plugins/container-run; import.rs `container_package` notları.

**Yapılacaklar**
- Nedeni bul (soket dizini izni, AppArmor, eklenti kullanıcısı); manifestte soket erişimini açık bildir (`needs.write` soket yolu ya da grup).
- Kök çalışma zamanında soket grubunu eklentiye ek grup olarak ver (D-122 düğüm grubu gibi); izin hatasında açık ileti.

**Bitti sayılır:** Survey `--container` VM'de grafana çalışıyor ya da nedeni sonuçta yazılı.

**Kapsam dışı:** rootless podman, docker motoru.
