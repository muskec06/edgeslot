# 02 — Cihaz kimliği ve uzak uç protokolü

**Amaç:** Her cihazın kendini kanıtlayabildiği, yalnızca dışarı bağlantı açan bir uzak uç.

**Oku:** docs/PACKAGE.md (imza), crates/edgeslotd/src/selfupdate.rs, D-006.

**Yapılacaklar**
- Cihaz anahtarı (Ed25519, ilk açılışta üretilir, `/etc/edgeslot/device.key`); kayıt = açık anahtarın sunucuya bildirilmesi.
- `edgeslotd agent` (veya çalışma zamanında isteğe bağlı modül): sunucuya yalnızca giden bağlantı, periyodik
  durum raporu (cihaz kimliği, mimari, çalışma zamanı ve eklenti sürümleri, update.json, yeniden başlama sayıları).
- Protokol belgesi (docs/FLEET.md), sürümlü; çekirdeğe yeni ağır bağımlılık girmez (TLS seçimi DECISIONS'a).
- Test: x86'da sahte sunucu; kopuk bağlantıda rapor tamponlanır, sınırlı bellekle.

**Bitti sayılır:** Sahte sunucuya 10 sanal cihaz kayıt olup rapor gönderiyor; boşta bellek artışı ölçülü (x86 + VM).

**Kapsam dışı:** Güncelleme dağıtımı (03), panel (06).
