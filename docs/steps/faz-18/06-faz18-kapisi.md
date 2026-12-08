# 06 — Faz 18 kapısı

**Amaç:** Filo çekirdeğini uçtan uca sınamak.

**Yapılacaklar**
- scripts/gate_faz18.py: sunucu + 20 sanal cihaz (gerçek edgeslotd + ajan, fleet_sim düzeni) kaydolur; panel API'si 20 çevrimiçi gösterir; bir cihaz durdurulunca eşik içinde çevrimdışı olur, geri gelince olay düşer; sahte imza ve iptal edilmiş cihaz reddedilir; sunucu boşta bellek (x86) ölçülür; panel ekran görüntüleri.
- aarch64 bulut VM'de bir cihaz kaydı (arm-native iş akışı) — mümkünse.
- Faz raporu; Faz 19 adım dosyaları (OTA dağıtım, uzaktan config, gruplar, denetim izi).
- Kapı kararı D-137 yetkisiyle otomatik (kullanıcı yönergesi 2026-12-08); DECISIONS'a yazılır.

**Bitti sayılır:** results/<tarih>-gate-faz18.json, rapor, Faz 19 tablosu.
