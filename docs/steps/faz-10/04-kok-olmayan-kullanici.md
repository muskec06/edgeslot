# 04 — Kök olmayan çalışma zamanında ayrı eklenti kullanıcısı

**Amaç:** Kök olmayan yolda eklenti çalışma zamanının kullanıcısıyla çalışıyor (D-104). subuid/subgid
(newuidmap) ile her eklentiye ayrı uid verilebilir mi.

**Oku:** supervisor.rs (`enter_userns`, `userns_maps`); mounts.rs; D-104.

**Yapılacaklar**
- /etc/subuid aralığı varsa newuidmap ile çoklu eşleme; yoksa bugünkü davranış + `features` notu.
- Landlock/seccomp ve günlük borusu sahipliğiyle etkileşim testi.

**Bitti sayılır:** subuid'li makinede iki eklenti farklı uid'le çalışıyor ya da nedeni ölçülü yazılı.

**Kapsam dışı:** Kökle ilgili mevcut yol.

**Not (uygulama):** subuid'li kullanıcı x86 konteynerde betikle kuruldu (`scripts/subuid_check.py`, kullanıcıyı kendi yaratıp siler). Aralığı olmayan kullanıcıda (nobody) davranış değişmedi; mevcut kök olmayan testler bunu sınar. /dev gizleme kök olmayan yolda hâlâ yok (ayrı adım).
