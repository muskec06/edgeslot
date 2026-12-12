# 04 — Denetim izinin görünürlüğü

**Amaç:** faz-27/04 sabitlemesi yalnız sunucu bayrağı ve stdout; yönetici bunun çalıştığını panelde göremiyor, gönderim hatası sessiz kalıyor.

**Oku:** crates/edgeslot-fleet/src/{anchor.rs, api.rs (`info`), observe.rs (metrikler)}, web/app.js (Etkinlik sayfası).

**Yapılacaklar**
- `/info`: `audit_anchor_every`, son baş (zaman, satır sayısı, kısa hash), hedef sayısı (yalnız admin ayrıntı görür).
- `/metrics`: son sabitlemenin zamanı ve başarısız gönderim sayısı.
- Panel Etkinlik sayfası: "Denetim izi" kutusu (son baş, hedefler maskeli, "İmzalı kayıt" düğmesi yanında).
- Sabitleme gönderimi tüm denemelerde başarısız olursa yerleşik uyarı.

**Kapsam dışı:** Tarayıcıda dışa aktarım doğrulaması.

**Bitti sayılır:** Testler yeşil; panel ve FLEET.md güncel.
