# 03 — Ubuntu 24.04 için AppArmor profili

**Amaç:** `apparmor_restrict_unprivileged_userns=1` olan makinelerde kök olmayan çalışma zamanı ayrı uid,
özel /dev ve `[[mount]]` veremiyor (Faz 11/05 ölçümü). edgeslotd için `userns` izni veren bir profil
(kurulumla gelen) bunu açabilir mi.

**Oku:** docs/MANIFEST.md (kök olmayan paragraf); scripts/install*; arm-native.yml.

**Yapılacaklar**
- `packaging/apparmor/edgeslotd` profili (yalnız `userns,` + gerekli olanlar; geniş izin yok); kurulum betiği yükler.
- arm-native'de profil yüklü/yüksüz subuid_check ve nginx --nonroot.

**Bitti sayılır:** Profil yüklüyken bulut VM'de subuid_check geçiyor ya da nedeni ölçülü yazılı.

**Kapsam dışı:** SELinux.
