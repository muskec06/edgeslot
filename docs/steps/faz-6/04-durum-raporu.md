# 04 — Cihaz durum raporu

**Amaç:** Ajan raporu bugün sürüm/güncelleme durumunu taşıyor; sahada "eklenti kaç kez yeniden başladı,
bellek ne" sorusu cevapsız. Açık kaynak tarafında kalan, filo panelinin de kullanacağı veri.

**Oku:** crates/edgeslot-tool/src/agent.rs (rapor); crates/edgeslotd/src/supervisor.rs (durum).

**Yapılacaklar**
- edgeslotd durum dosyası (eklenti başına yeniden başlatma, son çıkış, RSS, açılış zamanı); ajan rapora ekler.
- Rapor biçimi docs/REPO.md'de; `repo promote --reports` yeniden başlatma eşiğiyle de reddedebilir.

**Bitti sayılır:** fleet_sim kötü sürümü çökme sayısından da yakalıyor; rapor boyutu ölçülü.

**Kapsam dışı:** Panel/arayüz (ücretli filo kararı kullanıcıda).
