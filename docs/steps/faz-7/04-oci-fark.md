# 04 — OCI ve https için fark/devam indirmesi

**Amaç:** OCI deposundan (D-087) indirme bütün dosya; https (curl) yolunda aralık yanıtı önce dosyaya iniyor.

**Oku:** crates/edgeslot-tool/src/fetch.rs, delta.rs, oci.rs, http.rs.

**Yapılacaklar**
- `repo add oci://`: parça listesini paket artefaktına ikinci katman (ya da ayrı etiket) olarak koy.
- `Source::Oci` için `try_delta` (blob Range) ve kesilen indirmeyi sürdürme.
- curl yolunda aralıkları akışla yaz.
- `delta_measure.py --oci`.

**Bitti sayılır:** OCI ve http'de aynı tasarruf ölçülü; registry:2 ile test.

**Kapsam dışı:** Kayıt defteri kimlik yönetimi.
