# 03 — Nabız yükü altında geçmiş yazımı ölçümü

**Amaç:** faz-24/03 kilit tutma süresini yalnız tek başına ölçtü. Burada 10 000 cihazın nabzı sürerken geçmiş yazımının nabız gecikmesine (p50/p99) etkisi ölçülür.

**Oku:** crates/edgeslot-fleet/examples/history_size.rs, scripts/gate_faz22.py (nabız yükü).

**Yapılacaklar**
- Örnek ya da betik: 10 000 imzalı cihazdan sürekli nabız; arada anlık görüntü ve günlük yazımı; nabız p50/p99 gecikmesi, yazım varken ve yokken.
- Sonuç results/<tarih>-fleet-history-load.json dosyasına yazılır; p99 hedefi < 50 ms (x86). Aşılırsa neden ve düzeltme.

**Kapsam dışı:** Kart ölçümü (kart yok).

**Bitti sayılır:** Ölçüm dosyası repoda; hedef tutuyor ya da düzeltildi.
