# 04 — `edgeslot pull` için fark ve devam

**Amaç:** Depo indirmesi fark/devam yapıyor (faz-6/02, faz-7/04); tek referanslı `edgeslot pull` bütün dosya iniyor.

**Oku:** oci.rs (`pull`, `chunk_list`, `blob_range`); fetch.rs (`Remote`).

**Yapılacaklar**
- `pull` → fetch.rs'deki `Remote::Oci` yolunu kullansın (önbellekte parça varsa fark, `.part` varsa devam).
- Test: mock registry ile kesilen pull sürer, ikinci sürüm fark indirir.

**Bitti sayılır:** pull'da HTTP/OCI deposuyla aynı tasarruf; test yeşil.

**Kapsam dışı:** Etiket imzası.
