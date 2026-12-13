# 01 — Kademeli yapılandırma yayını

**Amaç:** Bugün yeni bir yapılandırma revizyonu seçicinin bütün cihazlarına aynı heartbeat turunda gider; hatalı bir değer (ör. yanlış Modbus adresi) bütün sahayı birden durdurabilir. Sürüm yayınındaki dalga/sağlık mantığı yapılandırmaya da gelmeli.

**Oku:** crates/edgeslot-fleet/src/configs.rs (`effective`, `configs_for`, `device_state`), rollouts.rs (dalga ve durdurma mantığı), fill.rs.

**Yapılacaklar**
- Revizyon kaydederken isteğe bağlı `waves` (ör. `[1, 10, 100]` yüzde) ve `soak` saniyesi; yoksa bugünkü gibi hepsi birden.
- Dalgadaki cihaz yeni revizyonu alır, diğerleri önceki revizyonda kalır (cihaz başına "hedef revizyon"); dalga `applied` + eklenti `soak` boyunca çalışır durumdaysa sonraki dalga.
- `failed` veya eklenti çöküşü eşiği aşılırsa yayın durur, olay + uyarı; "devam" / "geri al" (önceki revizyonun içeriğiyle yeni revizyon).
- Etiket değişkenli setlerle birlikte çalışır (cihaz revizyonu = hedef revizyon + yeniden doldurma).
- Panel: yapılandırma sayfasında dalga zaman çizelgesi ve durdur/devam.
- Test: üç dalga, ikinci dalgada çöken eklenti → durur, üçüncü dalga eski revizyonda kalır; gerçek ajanla uçtan uca (x86).

**Kapsam dışı:** Bakım penceresiyle dalga zamanlaması (pencere zaten gönderimi bekletir), A/B karşılaştırma.

**Bitti sayılır:** Testler yeşil; gerçek edgeslotd + ajanla durdurulan yayın kalan cihazlara gitmez.
