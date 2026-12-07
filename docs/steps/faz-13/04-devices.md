# 04 — Compose `devices` → manifest aygıtları

**Amaç:** zigbee2mqtt, Modbus RTU gibi servisler `devices: /dev/ttyUSB0:...` ister; Faz 12/04'te yalnız not.

**Oku:** manifest.rs aygıt tablosu (seri/I2C/GPIO); devices testleri (pty sahte arka uç); compose.rs.

**Yapılacaklar**
- `devices` girdisi manifestin seri/aygıt bildirimine (yetki = fd) eşlenir; eşlenemeyen not olur.
- Sahte pty ile uçtan uca test (kart yok, D-049).

**Bitti sayılır:** Compose'tan gelen seri aygıt pty arka ucuyla eklentiye fd olarak geçiyor (test).

**Kapsam dışı:** USB çalışırken takma/çıkarma.
