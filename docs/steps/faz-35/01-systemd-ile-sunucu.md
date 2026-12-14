# 01 — Gerçek init altında filo sunucusu

**Amaç:** install_fleet.sh yalnız `--prefix` kipinde sınandı (kapsayıcıda systemd yok). Bir müşteri sunucusunda servisin gerçekten açıldığı, yeniden başlatmadan sağ çıktığı, yükseltildiği ve kaldırıldığı görülmeli (Faz 34 açık konusu).

**Oku:** scripts/vm_init.py (başlık, Debian yolu), scripts/install_fleet.sh.

**Yapılacaklar**
- vm_init.py'ye `--fleet` kipi (veya scripts/vm_fleet_init.py): Debian 12 VM'de dist'ten install_fleet.sh; açılış 1: servis etkin ve çalışıyor, ilk belirteç bir kez; açılış 2: yeniden başlatma sonrası etkin, panel ve `/info` yanıt veriyor, SIGKILL sonrası systemd yeniden başlatır.
- Aynı VM'de daha yeni sürümle yeniden kurulum: yükseltme yedeği ve veri korunur; `--uninstall --purge` her şeyi kaldırır, kullanıcı silinir.
- Aynı VM'de bir cihaz kurulumu (`curl <sunucu>/install.sh | sh -s -- --fleet ...`): sunucuya kaydolur.

**Kapsam dışı:** OpenRC için filo sunucusu birimi, deb/rpm paketi.

**Bitti sayılır:** VM betiği yeşil, sonuç results/'a (öykünülmüş zamanlar; kart sayısı değil).
