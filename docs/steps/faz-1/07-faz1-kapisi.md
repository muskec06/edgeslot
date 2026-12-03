# 07 — Faz 1 kapısı [KART]

**Amaç:** Gerçek kartta değer var mı; paketleme ve güncellemeye yatırım yapılmalı mı?

**Oku:** docs/PROJECT.md §8 tablo; results/ son iki dosya.

**Yapılacaklar**
- `scripts/gate_faz1.py`: Modbus simülatörü → okuyucu → MQTT köprüsü zinciri uçtan uca (x86).
- Kullanıcıdan kartta kapı koşusu. DUR.
- Faz raporu: hedefler tuttu mu; Docker'a göre bellek ve açılış farkı.
- Kendi saha toplayıcımızda deneme için kısa uygunluk notu (≤20 satır).
- Faz 2 adım dosyalarını yaz; devam/yön değiştir/dur kararını kullanıcıya sor.

**Bitti sayılır:** Kapı yeşil, rapor ve Faz 2 adımları repoda, karar DECISIONS'ta.

**Kapsam dışı:** Faz 2 işleri.
