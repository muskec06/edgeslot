# 03 — Cihaz kaydı ve imzalı nabız

**Amaç:** Cihaz kendi anahtarıyla bir kez kaydolur; sonra imzalı nabız (envanter + sağlık) gönderir; sunucu çevrimiçi/çevrimdışı durumunu tutar.

**Oku:** docs/FLEET.md; crates/edgeslotd/src/sign.rs (anahtar dosya biçimi).

**Yapılacaklar**
- Kayıt jetonu: operatör üretir (süreli, kullanım sayılı, grup/etiket taşır); `POST /api/v1/enroll` {jeton, açık anahtar, ad, arch, sürüm} → cihaz kimliği.
- İmzalı istek: `X-Edgeslot-Device`, `X-Edgeslot-Time`, `X-Edgeslot-Signature` = Ed25519(alan dizgisi + yöntem + yol + zaman + gövde sha256); saat kayması penceresi, tekrar koruması.
- `POST /api/v1/devices/<id>/heartbeat`: runtime sürümü, arch, çalışma süresi, bellek, eklentiler (ad, sürüm, durum, yeniden başlatma, last_exit). Yanıt: istenen durum özeti (kanal, config sürümü).
- Operatör API: cihaz listesi/ayrıntı, etiket düzenleme, cihaz iptali (revoke → 403).
- Çevrimdışı eşiği (varsayılan 3 nabız aralığı); olay günlüğü (kayıt, ilk görülme, çevrimdışı, geri geldi).

**Bitti sayılır:** Testler: geçerli/sahte imza, eski zaman, iptal edilmiş cihaz, jeton tükenmesi.

**Kapsam dışı:** Ajan tarafı (04).
