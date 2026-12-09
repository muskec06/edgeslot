# 05 — Saha verisi önizlemesi

**Amaç:** Panelde cihazın ölçtüğü değerler görünsün (sayaç kWh, sıcaklık): "kutu çalışıyor"dan "veri akıyor"a.

**Oku:** crates/edgeslot-tool/src/fleet.rs (heartbeat gövdesi), eklentilerin bus konuları (docs/PROJECT.md'de grep "topic").

**Yapılacaklar**
- Ajan, manifestte `[fleet] preview = ["topic", ...]` bildirilen konuların son değerini (en fazla 16 değer, 256 bayt) nabızla gönderir; değer yalnız okunur, sahaya yazma yok.
- Sunucu son değerleri tutar; `GET /api/v1/devices/<id>` içinde `preview`.
- Panel: cihaz sayfasında "Live data" kartı; demo cihazları sayaç değerleri üretir.

**Kapsam dışı:** veri saklama/geçmiş grafiği, sahaya yazma (CLAUDE.md: yalnız açık onayla).

**Bitti sayılır:** Gerçek edgeslotd + modbus-sim zinciriyle değer panele gelir (x86); görüntü.
