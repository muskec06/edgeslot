# 04 — Başarısız güncellemede otomatik geri alma

**Amaç:** Yeni sürüm çalışmazsa insan müdahalesi olmadan eskisine dönülsün.

**Oku:** 03'ün kurulum kodu; supervisor yeniden başlatma politikası.

**Yapılacaklar**
- Sağlık ölçütü: eklenti N saniye içinde "ready" (denetim soketinde Hello) ve ilk M saniyede
  çökme yok; manifestte ayarlanabilir.
- Ölçüt tutmazsa `current` önceki sürüme döner, olay günlüğe ve durum dosyasına yazılır.
- Testler: açılışta çöken, hiç bağlanmayan, geç çöken sürüm → geri alma; iyi sürüm → kalır.

**Bitti sayılır:** Üç kötü senaryo testli; VM'de (armv7) de geçer.

**Kapsam dışı:** Çalışma zamanının kendi güncellemesi (05).
