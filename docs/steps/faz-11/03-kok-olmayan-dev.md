# 03 — Kök olmayan çalışma zamanında /dev gizleme

**Amaç:** Kök olmayan yolda eklentiler /dev'in tamamını görüyor (bağlama ad alanı yok uyarısı).
04 (Faz 10) ile her eklenti kendi kullanıcı ad alanında; orada özel /dev de kurulabilir.

**Oku:** supervisor.rs (`private_dev_mounts`, `ChildSetup::run`, `UserNs`); D-104, D-109.

**Yapılacaklar**
- Kullanıcı ad alanı varken (subuid ya da `[[mount]]`) `private_dev_mounts`; aygıt düğümleri bind ile.
- Kullanıcı ad alanı yokken bugünkü uyarı; `features` bunu söylesin.
- Ad alanı yalnız /dev için açılsın mı (subuid yokken de): ölç, karar yaz.

**Bitti sayılır:** subuid'li kök olmayan çalışma zamanında eklenti /dev'de yalnız izinli düğümleri görüyor; test.

**Kapsam dışı:** Kök yol.

**Not (uygulama):** Karar: ad alanı subuid yokken de açılır (D-113); ölçüm results/2026-12-06-nonroot-dev-cost.json (iki koşu: +559 µs, +385 µs medyan). AppArmor kısıtlı makinede (probe başarısız) davranış eskisi gibi.
