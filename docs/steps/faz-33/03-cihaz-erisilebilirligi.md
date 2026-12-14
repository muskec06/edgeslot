# 03 — Sahada en kötü cihazlar

**Amaç:** Saha raporu sahanın oranını veriyor ama düşük oranın hangi cihazlardan geldiğini göstermiyor; saha ekibi önce hangi cihaza gideceğini bilmeli.

**Oku:** crates/edgeslot-fleet/src/daily.rs, history.rs (biçim 3), devices.rs (`sample`).

**Yapılacaklar**
- Cihaz başına son 35 UTC günün çevrimiçi ve ölçülen saniyeleri (kompakt dizi), history.bin biçim 4'te; eski biçim okunur.
- `GET sites/report?month=&site=<v>`: o sahanın en kötü 20 cihazı (oran, kesinti sayısı, en uzun kesinti); kapsamlı hesap yalnız kendi sahası.
- Panel: saha raporunda satıra tıklayınca en kötü cihazlar, cihaz sayfasına bağlantı.
- Ölçüm (x86): 10 000 cihazda bellek ve history.bin artışı, yazma süresi.
- Test: üç cihazdan biri 6 saat çevrimdışı → listenin başında.

**Kapsam dışı:** 35 günden uzun cihaz geçmişi, cihaz başına CSV dışa aktarma.

**Bitti sayılır:** Testler yeşil; 10 000 cihazda ek bellek ≤ 5 MB (x86).
