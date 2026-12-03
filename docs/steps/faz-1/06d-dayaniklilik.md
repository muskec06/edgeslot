# 06d — Dayanıklılık: uzun koşu, rastgele öldürme, bulandırma (kartsız)

**Amaç:** Saha cihazında haftalarca çalışacak bir çalışma zamanının sızıntı ve çökme
davranışını kartsız sınamak.

**Oku:** crates/edgeslotd/src/{control,bus,supervisor}.rs.

**Yapılacaklar**
- Uzun koşu (x86, ≥30 dk hızlandırılmış): zincir + rastgele eklenti öldürme; çalışma zamanı
  RSS'i ve fd sayısı sabit mi, kayıp sayısı raporlanır.
- Denetim protokolü ve manifest ayrıştırıcısı için bulandırma (cargo-fuzz yoksa std ile
  rastgele girdi üreten test); Modbus çerçeve ayrıştırıcısı ve MQTT paket okuyucu da.
- Bulunan her hata için gerileme testi.

**Bitti sayılır:** Soak sonucu results/'ta; bulandırıcılar check'te kısa koşuyla.

**Kapsam dışı:** Kart üzerinde soak (Faz 2 veya kart gelince).
