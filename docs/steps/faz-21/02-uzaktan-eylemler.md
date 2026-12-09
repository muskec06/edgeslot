# 02 — Uzaktan eylemler

**Amaç:** Operatör panelden bir eklentiyi yeniden başlatsın veya cihaza "şimdi güncelleme turu" dedirtsin.

**Oku:** crates/edgeslot-tool/src/fleet.rs (Desired, follow_logs), crates/edgeslotd/src/supervisor.rs (yeniden başlatma yolu, config uygulaması).

**Yapılacaklar**
- Komut kaydı: `{id, device, action: restart-plugin|update-now, plugin?, state: queued|sent|done|failed, result}`; nabız yanıtında taşınır, ajan imzalı sonuçla bildirir.
- edgeslotd tarafı: ajanın tetiklediği yeniden başlatma (slot klasöründe işaret dosyası; edgeslotd izler) — yeni soket açmadan, yetki modeli değişmeden.
- API: `POST /api/v1/devices/<id>/actions` (operator), `GET .../actions`; olay günlüğüne `device.action`.
- Panel: cihaz sayfasında eklenti satırında "Restart", üstte "Check for updates now"; sonuç bildirimi.
- Saha cihazına (inverter, PLC) yazma DEĞİL: yalnız eklenti süreci yeniden başlatılır.

**Kapsam dışı:** cihazı yeniden başlatma (reboot), kabuk erişimi.

**Bitti sayılır:** Gerçek edgeslotd + ajanla uçtan uca test: eklentinin PID'i değişir; sonuç panelde.
