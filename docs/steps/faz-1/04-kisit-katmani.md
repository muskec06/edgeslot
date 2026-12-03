# 04 — Kısıt katmanı

**Amaç:** Eklentinin bildirmediği dosyaya ve ağa erişememesi.

**Oku:** Faz 0/05 devir notu; kart kurulum sonucu (hangi çekirdek özelliği var).

**Yapılacaklar**
- Landlock (dosya) + seccomp (sistem çağrısı) + ağ ad alanı; varsayılan: ağ kapalı, yalnız kendi dizini.
- BeagleBone'un çekirdeği (01 sonucu) Landlock'suz olabilir: zayıf kip orada gerçek durum.
- Özellik yoksa (eski çekirdek) davranış: başlatmayı reddet ya da uyar (manifestte `strict` bayrağı).
- Testler: izinsiz dosya, izinsiz ağ, yasak sistem çağrısı reddedilir; izinli olanlar çalışır.

**Bitti sayılır:** check temiz; ret testleri x86'da yeşil; kartta doğrulama komutu hazır; push.

**Kapsam dışı:** İmza doğrulama (Faz 2).
