# 02 — Toplu etiket atama

**Amaç:** Kapsamlı roller etiketle çalışıyor ama etiketler cihaz cihaz düzenleniyor. Sahaya geçişte yüzlerce cihaza `site`/`line` atamak tek işlem olmalı.

**Oku:** crates/edgeslot-fleet/src/{devices.rs (`labels`, PATCH device), scope.rs}, web/app.js (Devices listesi seçimi).

**Yapılacaklar**
- `POST /api/v1/devices/labels` `{"devices":[..] | "selector":{..}, "set":{..}, "remove":[..]}` (operator); yanıt değişen cihaz sayısı; tek olay `device.labels` (sayı + özet).
- Kapsamlı hesap yalnız kendi cihazlarına uygular ve kapsam anahtarını değiştiremez (kendini kapsam dışına atamaz).
- CSV içe aktarma: `id,label=value,...` (panelde dosya seç, önizleme, uygula).
- Test: seçiciyle atama, kapsamlı hesabın kapsam anahtarı denemesi 403.

**Kapsam dışı:** Etiket şemaları/zorunlu etiketler.

**Bitti sayılır:** Testler yeşil; 1000 cihaza tek istekle atama süresi ölçülmüş (x86).
