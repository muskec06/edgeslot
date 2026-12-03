# 03 — Süreç yöneticisi

**Amaç:** Eklentileri başlatan, izleyen ve çökeni tek başına yeniden başlatan çekirdek.

**Oku:** crates/edgeslotd manifest tipleri (imzalar).

**Yapılacaklar**
- Başlatma: temiz ortam değişkenleri, kendi çalışma dizini, stdout/stderr dosyaya (boyut sınırlı döngüsel günlük).
- İzleme: çıkış kodu, yeniden başlatma politikası (üstel bekleme, üst sınır, art arda N çöküşte durdur).
- Düzgün kapanış: SIGTERM → süre → SIGKILL; çalışma zamanı kapanırken eklentiler de kapanır (yetim süreç kalmaz).
- cgroup v2 varsa bellek/işlemci sınırı; yoksa uyarı ve setrlimit ile daha zayıf sınır.
- Testler: çöken eklenti yeniden başlar, diğerleri etkilenmez; bellek sınırını aşan eklenti durdurulur; yetim süreç yok.

**Bitti sayılır:** check temiz; çökme ve sınır testleri yeşil; push.

**Kapsam dışı:** Eklentiler arası veri (04), aygıt erişimi (05).
