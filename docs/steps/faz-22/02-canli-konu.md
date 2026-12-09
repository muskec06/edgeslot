# 02 — Canlı konu ekleme

**Amaç:** Filodan kurulan ve yeni bus konusu bildiren eklenti, edgeslotd yeniden başlatılmadan çalışsın (bugün: "topic ... is new; restart edgeslotd to apply").

**Oku:** crates/edgeslotd/src/bus.rs (Topic, Bus), supervisor.rs (sync_installed), control.rs (Open izni).

**Yapılacaklar**
- Bus'a çalışırken konu ekleme (halka ilk bildirimde yaratılır; var olan konunun kayıt boyutu değişirse eski davranış: yeniden başlatma uyarısı).
- Var olan aboneler etkilenmez; yeni yayıncı/abone aynı halkayı alır.
- Test: canlı kurulumla yeni konulu eklenti başlar, abonesi kayıt alır; kayıt boyutu değişikliği reddedilir.

**Kapsam dışı:** Konu silme/çöp toplama (kullanılmayan halka çalışma süresince kalır; bellek notu).

**Bitti sayılır:** gate_faz21'deki edgeslotd yeniden başlatması kaldırılır ve saha verisi kontrolü geçer.
