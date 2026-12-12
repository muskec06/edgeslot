# 01 — Kapsamlı hesaba filo geçmişi

**Amaç:** faz-29/03b'de kapsamlı hesaba filo geçmişi grafiği kapandı (tüm filonun sayıları başka sahaları sızdırır). Saha ekibi kendi cihazlarının çevrimiçi/bozuk eğrisini görebilmeli.

**Oku:** crates/edgeslot-fleet/src/{devices.rs (`GET history`, örnekleme), history.rs (örnek biçimi), scope.rs (`scope_gate`)}, web/app.js (Overview `#hist`).

**Yapılacaklar**
- Örneklemede her örnek, sunucuda seçilen tek etiket anahtarına göre (`serve --history-by site`, varsayılan yok) değer başına sayılar da tutar; sınır: en çok 64 değer, gerisi "other".
- `GET /history` kapsamlı çağırana, kapsamı o anahtarın tek değerine eşitse o değerin eğrisini döndürür; değilse 403 kalır.
- Panel: kapsamlı hesapta grafik geri gelir; yoksa mevcut açıklama.
- Bellek/disk maliyeti x86'da ölçülür (10k cihaz, 64 site, 24 sa).
- Test: iki saha, kapsamlı hesap yalnız kendi sayılarını görür.

**Kapsam dışı:** Birden çok etiket anahtarına göre geçmiş, geriye dönük doldurma.

**Bitti sayılır:** Testler yeşil; kapsamlı hesap kendi eğrisini görür, başka sahanın sayısı yanıtta yok; ek bellek ölçülmüş.
