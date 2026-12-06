# 02 — Eklentiler arası başlatma sırası

**Amaç:** Çok servisli kurulumlarda (telegraf → influxdb, edgex → secret store) bir eklenti diğerinin
portu açılmadan başlıyor ve geri çekilme döngüsüne giriyor. Manifestte bağımlılık yok.

**Oku:** manifest.rs (`validate_set`); supervisor.rs (`start_all`, `tick`).

**Yapılacaklar**
- `after = ["<eklenti>"]` (+ isteğe bağlı hazır olma: kontrol soketi `ready` ya da TCP portu açık).
- Döngü ve eksik eklenti `validate_set`'te hata; bağımlı çökerse bağımlılar yeniden başlamaz (yalnız o).

**Bitti sayılır:** influxdb + telegraf ikilisinde telegraf ilk denemede çalışıyor; döngü testle reddediliyor.

**Kapsam dışı:** Ağ ad alanları arası yönlendirme.

**Not (2026-12-06):** Ölçüm influxdb yerine mosquitto + telegraf (mqtt_consumer, broker yoksa telegraf başlangıçta durur) ile yapıldı; mosquitto ilk açılışta `--init "sleep 2"` ile hazırlanıyor.
