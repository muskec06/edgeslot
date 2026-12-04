# 06 — Docker imajlarının dönüştürülebilirliği (araştırma, ölçerek)

**Amaç:** Hangi gerçek imajların .slot'a dönüşebileceğini tahminle değil ölçerek bulmak (D-068).

**Oku:** docs/MANIFEST.md, D-060, D-068.

**Yapılacaklar**
- Edge'de yaygın 20–30 imaj listesi (MQTT broker, Modbus/OPC-UA köprüleri, telegraf, exporter'lar, nats,
  caddy, node-red vb.); her biri çekilip incelenir: taban (scratch/distroless/alpine/debian), giriş ikilisi statik mi,
  dinamikse kütüphane listesi, mutlak yol erişimleri, çok süreç/init, root isteği, mimariler.
- Sınıflandırma: statik / musl-dinamik / glibc-dinamik / yorumlanan / dönüşmez; sonuç results/'a.
- Eşleme tablosu (Docker yapılandırması → slot.toml) ve eksik manifest alanları (ör. `env`) önerisi.

**Bitti sayılır:** Sınıflandırma sonucu repoda; 07'nin kapsamı buna göre güncel.

**Kapsam dışı:** Dönüştürücü kodu (07).
