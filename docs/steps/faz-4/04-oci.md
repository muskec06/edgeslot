# 04 — OCI kayıt depolarıyla gönderme/çekme

**Amaç:** `.slot` paketlerini standart OCI kayıt depolarında (Docker Hub, GHCR, Harbor, registry:2) tutmak.

**Oku:** 03'ün `edgeslot` aracı; OCI distribution ve artifact (manifest `artifactType`) belirtimi.

**Yapılacaklar**
- `edgeslot push <dosya.slot> <ref>` / `edgeslot pull <ref>`: .slot tek katmanlı OCI artifact olarak;
  ek açıklamalarda ad, sürüm, mimariler. Kimlik doğrulama: anonim + token (Docker config okunur).
- İmza doğrulaması değişmez (paketin kendi imzası); OCI özeti yalnızca aktarım bütünlüğü.
- Test: yerel `registry:2` kapsayıcısı; aynı paket depodan (03) ve OCI'den aynı kurulumu verir.

**Bitti sayılır:** Yerel kayıt deposuyla gönder/çek/kur uçtan uca, testli; belge.

**Kapsam dışı:** Dış hizmet hesabı (Docker Hub/GHCR'ye gerçek gönderim kullanıcı onayıyla).
