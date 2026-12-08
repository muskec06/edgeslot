# 03 — Cihazdan canlı günlük

**Amaç:** Sahadaki bir eklentinin günlüğünü panelden, cihaza bağlanmadan görmek.

**Oku:** crates/edgeslotd/src/supervisor.rs (plugin.log), crates/edgeslot-tool/src/fleet.rs.

**Yapılacaklar**
- Operatör `POST /api/v1/devices/<id>/logs {plugin, lines}` ister; nabız yanıtı isteği taşır; ajan eklentinin plugin.log kuyruğunu (en çok 64 KiB) imzalı istekle yükler; sunucu kısa süre saklar.
- Ajan günlük yolunu bilmek için `--state-dir` (varsayılan edgeslotd'unki).
- Takip kipi: istek açıkken her nabızda yeni satırlar; nabız aralığı bu sürede kısalır (ajan ipucu).
- Panel: cihaz sayfasında "Logs" sekmesi, eklenti seçimi, otomatik kaydırma.

**Bitti sayılır:** Uçtan uca test (gerçek edgeslotd + ajan); panel görüntüsü.
