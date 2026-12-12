# 05 — Yedeğin kalıntıları

**Amaç:** faz-29/01 açıkları: kayıtlar kilit altında ara dosyaya yazılıyor (10k+10k'da en uzun yanıt 141 ms), `admin backup --data` geçmişi belleğe okuyor; denetim raporu tüm kaydı okuyor.

**Oku:** crates/edgeslot-fleet/src/{store.rs (`backup_spool`), backup.rs, main.rs (çevrimdışı yedek), report.rs}.

**Yapılacaklar**
- Kayıt ara dosyası kilit altında yalnız anlık kopya (ör. kayıt başına `Arc`/sürüm) alır, yazım kilit dışında; en uzun yanıt ölçülür.
- Çevrimdışı yedek geçmişi dosyadan akıtır.
- Denetim raporu yalnız ilgili olay türlerini satır satır süzer (tüm satırları ayrıştırmadan); 1 M olayda süre ve bellek ölçülür.

**Kapsam dışı:** Artımlı yedek, sıkıştırma.

**Bitti sayılır:** Yedek sırasında en uzun nabız yanıtı < 50 ms (x86, 10k+10k); testler yeşil.
