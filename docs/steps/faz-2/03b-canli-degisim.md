# 03b — Çalışan daemon'da sürüm değişimi

**Amaç:** `install` sonrası çalışan edgeslotd yalnız o eklentiyi yeni sürümle yeniden başlatsın.

**Oku:** 03a'nın crates/edgeslotd/src/install.rs'i; supervisor.rs (`Supervisor`, `shutdown`, `spawn`).

**Yapılacaklar**
- Daemon `current` bağlarını düzenli (≈1 sn) okur; hedef değişince yeni manifesti yükler, doğrular,
  yalnız o eklentiyi durdurup yeni sürümle başlatır (diğerleri kesintisiz).
- Yeni slot (ilk kurulum) daemon çalışırken eklenir; konu tanımı değişen/çakışan sürüm reddedilir
  ve eski sürüm çalışmaya devam eder (günlüğe yazılır).
- Testler: gerçek edgeslotd + `install` ile 1.0→2.0; diğer eklentinin pid'i değişmez; geçersiz manifest → eski kalır.

**Bitti sayılır:** Testler yeşil; check temiz.

**Kapsam dışı:** Sağlık ölçütü ve otomatik geri alma (04).
