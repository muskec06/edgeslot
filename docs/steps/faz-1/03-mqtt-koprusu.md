# 03 — MQTT köprüsü

**Amaç:** Yerel konuları dış dünyaya taşımak; bağlantı koptuğunda veri kaybetmemek.

**Oku:** Veri yolu SDK arayüzü.

**Yapılacaklar**
- `plugins/mqtt-bridge`: seçili konuları MQTT'ye yayınlar (JSON ya da ikili), TLS isteğe bağlı.
- Kesintide disk üzerinde sınırlı tampon; bağlantı dönünce sıralı gönderim.
- Manifestte `net` izni yalnız aracı adresine.
- Test: yerel aracı (mosquitto ya da gömülü test aracı), bağlantı kes-geri getir senaryosu.

**Bitti sayılır:** check temiz; kesinti testinde kayıp yok; push.

**Kapsam dışı:** Buluttan komut alma, cihaz yönetimi.
