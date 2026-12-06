# 03 — docker-compose dosyasından eklenti seti

**Amaç:** Sahadaki kurulumlar tek imaj değil compose dosyası. `edgeslot import-compose <dosya>`
her servis için paket + `after` (depends_on) + ortam/port/volume eşlemesi üretsin.

**Oku:** import.rs (`import`, `Options`); 02'nin `after` alanı.

**Yapılacaklar**
- compose v3 alt kümesi: image, command, environment, ports, volumes (adlı ve bağlama), depends_on.
- Desteklenmeyen alanlar not olarak; YAML için yeni bağımlılık gerekirse önce std/mevcut crate'e bak.

**Bitti sayılır:** mosquitto + telegraf + influxdb compose'u içe aktarılıp üç eklenti birlikte çalışıyor (x86).

**Kapsam dışı:** compose ağları, ölçekleme (replicas), build bölümü.

**Not (uygulama):** ölçüm influxdb:1.8-alpine ile ve compose'ta açık `command: influxd -config /etc/influxdb/influxdb.conf` ile yapıldı (imajın giriş betiği config'i bulamayınca /nonexistent kullanıyordu). Servisler ortak host ağında: telegraf.conf 127.0.0.1 kullanır.
