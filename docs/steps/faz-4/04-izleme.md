# 04 — İzleme ve uyarı

**Amaç:** Filonun sağlığını görmek: son görülme, bellek, çökme/geri alma, eklenti durumu.

**Oku:** 02'nin rapor biçimi; crates/edgeslotd/src/supervisor.rs (durumlar).

**Yapılacaklar**
- Rapora metrikler: daemon RSS, eklenti başına RSS ve yeniden başlama, son geri alma, disk.
- Sunucuda: son görülme eşiği, çökme döngüsü ve geri alma için uyarı kuralları (basit, dosya tabanlı yapılandırma).
- Eklenti günlüklerinin son N satırını isteğe bağlı çekme (cihaz sınırlı boyut gönderir).

**Bitti sayılır:** Sanal filoda öldürülen eklenti ve kopan cihaz uyarı üretiyor; test var.

**Kapsam dışı:** Grafik panel (06), uzun süreli metrik saklama.
