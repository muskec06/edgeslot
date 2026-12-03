# 02 — Modbus okuyucu eklentisi

**Amaç:** İlk gerçek protokol: Modbus RTU/TCP'den kayıt okuyup konuya yayınlamak.

**Oku:** crates/edgeslot-sdk genel arayüzü.

**Yapılacaklar**
- `plugins/modbus-reader`: yapılandırma (slave, kayıt listesi, periyot, ölçek); RTU için geçirilen seri fd, TCP için bildirilen adres.
- Bir hatta aynı anda tek istek; zaman aşımı ve yeniden deneme; hata sayaçları konuya.
- Test: yerleşik küçük Modbus simülatörü (pty üzerinden RTU, yerel TCP).
- Yalnız okuma. Yazma komutu bu adımda yok.

**Bitti sayılır:** check temiz; simülatörden okunan değerler konuda doğru; push.

**Kapsam dışı:** Gerçek cihaza bağlanma (kullanıcı onayı gerekir), yazma komutları.
