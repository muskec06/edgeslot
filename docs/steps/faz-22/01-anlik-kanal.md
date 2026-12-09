# 01 — Anlık kanal

**Amaç:** Panelden istenen yeniden başlatma, günlük izleme ve yapılandırma cihaza bir sonraki nabzı (kurulum varsayılanı 300 s) beklemeden, saniyeler içinde ulaşsın.

**Oku:** crates/edgeslot-tool/src/fleet.rs (heartbeat, run_actions, follow_logs), crates/edgeslot-fleet/src/actions.rs, logs.rs, http.rs (işçi havuzu).

**Yapılacaklar**
- İmzalı uzun yoklama: `POST /api/v1/devices/<id>/wait` (en çok 25 s açık kalır; cihaz için bekleyen iş varsa hemen döner). İşçi havuzunu tıkamamak için bekleyenler ayrı tutulur (iş parçacığı başına bağlantı değil).
- Ajan nabız aralığında bekleme ucunu tutar; yanıt gelince hemen tur atar (eylem, günlük, yapılandırma).
- Panel: "restart queued" süresi ölçülür; istek → yeniden başlatma süresi x86'da.

**Kapsam dışı:** WebSocket, cihazdan sunucuya sürekli akış, sahaya yazma.

**Bitti sayılır:** Gerçek edgeslotd + ajan: 300 s nabızda yeniden başlatma < 5 s (x86); 1000 sanal cihaz bekleme ucunu tutarken nabız p99 hedefi korunur.
