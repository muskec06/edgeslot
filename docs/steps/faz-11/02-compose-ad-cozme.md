# 02 — Compose servis adları ve sağlık denetimi

**Amaç:** Compose dosyalarında servis adı adres olarak geçiyor (`tcp://broker:1883`); bugün not düşülüyor,
operatör 127.0.0.1 yazıyor (D-108). Servis adları eklentinin görünümünde 127.0.0.1'e çözülsün;
`healthcheck` mümkünse `ready_port`/hazır işaretine dönüşsün.

**Oku:** compose.rs; import.rs `[[mount]]`/`[[link]]` yazımı; mounts.rs (paket dosyası bağlama); D-098, D-107.

**Yapılacaklar**
- Paket içinde `/etc/hosts` (host'unkinin satırları + servis adları → 127.0.0.1) ve `[[mount]] source` ile
  kendi yolunda; yalnız `--mounts` ile, yoksa bugünkü not.
- `healthcheck.test` içinde port geçiyorsa `ready_port`; yoksa not.
- edge-stack compose'u servis adlarıyla (telegraf.conf `tcp://mosquitto:1883`) değişmeden çalışsın.

**Bitti sayılır:** edge-stack, servis adlı haliyle compose_check'ten geçiyor (x86).

**Kapsam dışı:** Compose ağları arası yalıtım, DNS sunucusu.

**Not (uygulama):** `/etc/hosts` cihazın kendi satırlarını taşımaz (import makinesi cihaz değil): yalnız localhost + servis adları. telegraf'ın `ready_port`'u imajın ilk TCP portu 8094 (hiç açılmayabilir); compose'ta healthcheck yoksa telegraf'ı bekleyen eklenti takılabilir — not olarak kaldı.
