# 07 — Güvenlik denetimi: filo sunucusu ve panel

**Amaç:** Filo sunucusu (API, cihaz kimliği, panel) için saldırgan gözüyle inceleme ve düzeltme.

**Oku:** docs/SECURITY.md (06'nın tehdit modeli), crates/edgeslot-fleet/src/{api.rs, http.rs, devices.rs (imzalı nabız, nonce, wait), users.rs, alerts.rs (webhook), logs.rs, configs.rs, rollouts.rs}, web/app.js (h() kaçışı, innerHTML kullanımı).

**Yapılacaklar**
- Kimlik ve yetki: rol sınırları (viewer/operator/admin) her uçta, token/oturum çerezi, CSRF başlığı, giriş hız sınırı, token karşılaştırması sabit zamanlı mı.
- Cihaz kanalı: imza kapsamı (yöntem, yol, gövde, zaman), tekrar saldırısı, kaydı iptal edilmiş cihaz, `/wait` ile kaynak tüketme, başka cihazın adına yazma.
- Girdi sınırları: gövde/başlık boyutu, JSON derinliği, bağlantı ve park sınırları (yavaş istemci), log/önizleme/config boyutları.
- Panel: kullanıcı/cihaz kaynaklı her metnin kaçışı (ad, etiket, olay mesajı, önizleme), CSP, webhook hedefleriyle SSRF (iç ağ adresleri).
- Basit bulanıklaştırma (fuzz) testi: rastgele/bozuk istekler sunucuyu düşürmez.
- Bulgular SECURITY.md tablosuna; kritik/yüksek olanlar düzeltilir + regresyon testi.

**Kapsam dışı:** TLS sonlandırma (ters vekil işi, FLEET.md'de yazılı), dış sızma testi hizmeti.

**Bitti sayılır:** Bulgu tablosu tamam; kritik/yüksek açık yok; fuzz testi check'te; check yeşil.
