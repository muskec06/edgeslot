# 02 — Webhook: DNS yeniden bağlamaya karşı adres sabitleme

**Amaç:** SECURITY F3'teki kalan risk: denetim anında dış, bağlanma anında yerel adrese çözülen ad. Bağlantı, denetlenen adrese yapılır.

**Oku:** crates/edgeslot-fleet/src/alerts.rs (`check_target`, webhook gönderimi).

**Yapılacaklar**
- Adı bir kez çöz, adresleri denetle, yalnız denetlenen adrese bağlan (Host başlığı ad olarak kalır); https için SNI ve sertifika adı değişmez.
- Test: önce dış, sonra 127.0.0.1 dönen sahte çözücüyle gönderim reddedilir.
- SECURITY.md F3 güncellenir.

**Kapsam dışı:** Giden vekil (proxy) desteği.

**Bitti sayılır:** Test yeşil; F3 "kalan risk" satırı kapanır.
