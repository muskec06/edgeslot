# 04 — Sunucu gözlemi

**Amaç:** Filo sunucusunu işleten kişi onu kendi izleme sistemiyle (Prometheus biçimi) izleyebilsin.

**Oku:** crates/edgeslot-fleet/src/http.rs (sayaçlar), api.rs (`healthz`), devices.rs (summary).

**Yapılacaklar**
- `GET /metrics` (Prometheus metin biçimi; ayrı salt-okuma token'ı veya `--metrics-listen` yerel adres): istek sayısı/süre dağılımı, açık bağlantı, bekleyen ajan, çevrimiçi/çevrimdışı/sorunlu cihaz, yayın ve uyarı durumları, bellek (RSS), yedek yaşı.
- `GET /readyz` (veri klasörü yazılabilir, kilit tutuluyor).
- Belge: örnek Prometheus kazıma yapılandırması ve iki uyarı kuralı.

**Kapsam dışı:** Dağıtık izleme, harici log toplayıcıya gönderim.

**Bitti sayılır:** Biçim birim testi (promtool yoksa ayrıştırıcıyla); 10 000 cihazda `/metrics` yanıt süresi < 50 ms (x86).
