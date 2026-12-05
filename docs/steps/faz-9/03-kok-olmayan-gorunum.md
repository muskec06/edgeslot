# 03 — Kök olmayan çalışma zamanında imaj görünümü

**Amaç:** `[[mount]]` bugün kök ister (D-098). Kullanıcı ad alanı (unprivileged userns) ile kök olmayan
çalışma zamanı da bağlama yapabilir mi; yapamıyorsa import'un yol yeniden yazma yedeği yeterli mi.

**Oku:** mounts.rs (`Plan`); supervisor.rs (`new_mount_ns`, `ChildSetup`); sandbox.rs.

**Yapılacaklar**
- Kök değilken `CLONE_NEWUSER|CLONE_NEWNS` ile aynı planı dene; uid eşlemesi, Landlock ve seccomp ile etkileşim.
- Çekirdek/dağıtım kısıtları (apparmor userns kısıtı, sysctl) `features` çıktısına.

**Bitti sayılır:** Kök olmayan çalışma zamanında nginx `--mounts` paketi çalışıyor ya da nedeni ölçülü yazılı.

**Kapsam dışı:** Kökle ilgili mevcut yolun değişmesi.
