# 05 — Yetki = dosya tanımlayıcısı

**Amaç:** Eklentinin yalnızca manifestte bildirdiği aygıtı görebilmesi.

**Oku:** Manifest `needs` alanı; süreç yöneticisinin başlatma işlevi.

**Yapılacaklar**
- Aygıt arayüzü (trait) + arka uçlar: gerçek (`/dev/tty*`, `/dev/i2c-*`, gpio-cdev) ve sahte (seri için pty çifti, I2C/GPIO için bellek içi).
- Çalışma zamanı aygıtı açar, ayarlar (baud vb.), tanımlayıcıyı el sıkışmada eklentiye geçirir.
- Eklenti süreci /dev'i göremez: ayrı mount ad alanı ya da Landlock (hangisi mümkünse; yoksa belgelenmiş zayıf kip).
- SDK: `Serial`, `I2c`, `GpioLine` sarmalayıcıları geçirilen fd üzerinde çalışır.
- Testler: bildirilen pty'den okuma/yazma çalışır; bildirilmeyen yolu açma girişimi reddedilir; iki eklenti aynı aygıtı isteyince başlatma hatası.

**Bitti sayılır:** check temiz; izin ve ret testleri yeşil; push.

**Kapsam dışı:** Ağ kısıtı ve seccomp (Faz 1/04), gerçek kartta deneme (Faz 1).
