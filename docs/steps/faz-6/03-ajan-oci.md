# 03 — Ajanın OCI deposunu izlemesi

**Amaç:** Ajan bugün yalnız HTTP/klasör deposunu izliyor; paketleri zaten OCI'de tutanlar (`edgeslot push`)
için ayrı depo gerekmesin.

**Oku:** crates/edgeslot-tool/src/agent.rs, oci.rs; docs/REPO.md "OCI".

**Yapılacaklar**
- `edgeslot agent --repo oci://registry/repo` : kanal = etiket; sürüm yeniden oynatmaya karşı imzalı
  dizin artefaktı (serial) aynı depoda.
- fleet_sim'in OCI varyantı (registry:2), 5 cihaz.

**Bitti sayılır:** canary/terfi/geri alma akışı OCI kaynağıyla yeşil.

**Kapsam dışı:** Kayıt defteri kimlik yönetimi (mevcut EDGESLOT_REGISTRY_AUTH yeterli).
