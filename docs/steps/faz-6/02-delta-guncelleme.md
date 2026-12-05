# 02 — Fark (delta) güncellemesi

**Amaç:** İçe aktarılan paketler 16–110 MB; küçük bir sürüm farkı için cihaz bütün paketi indiriyor.
Hücresel bağlantılı sahada trafik maliyettir.

**Oku:** docs/REPO.md; crates/edgeslot-tool/src/fetch.rs; results/2026-12-04-x86-fleet-sim-20.json (trafik).

**Yapılacaklar**
- Depoda içerik tanımlı parçalar (std ile, yeni bağımlılık yok): dizin her sürüm için parça listesi taşır;
  ajan önbellekteki eski sürümden eşleşen parçaları kullanır, yalnız eksikleri indirir; paket yine
  bütün olarak imzayla doğrulanır.
- Ölçüm: nats ve promtail'in iki gerçek sürümü arasında indirilen bayt (tam / fark), x86.

**Bitti sayılır:** fleet_sim'de ikinci güncellemenin trafiği ölçülü düşük; imza zinciri değişmedi.

**Kapsam dışı:** İkili yamalama (bsdiff), sıkıştırma biçimi değişikliği.
