# 04 — Veri yolu

**Amaç:** Eklentilerin birbirini tanımadan, kopyasız konuştuğu konu tabanlı yayınla-abone ol.

**Oku:** crates/edgeslot-proto mesaj tipleri.

**Yapılacaklar**
- Denetim kanalı: eklenti başına Unix soketi (socketpair), uzunluk önekli ikili mesajlar, protokol sürümü el sıkışması.
- Konu başına memfd halka tampon (tek yazar, çok okur; sabit kayıt boyutu; sıra numarası; taşmada en eskiyi ez ve sayaç tut).
- memfd tanımlayıcısı SCM_RIGHTS ile abonelere geçirilir; uyandırma eventfd ile.
- `edgeslot-sdk`: `Publisher::send(&[u8])`, `Subscriber::recv()`; `unsafe` yalnız mmap sınırında.
- Testler: 1→3 abone, yavaş abone kayıp sayacı, abone ölünce yayıncı etkilenmez. Bench: mesaj başına gecikme (p50/p99) ve MB/sn.

**Bitti sayılır:** check temiz; x86'da 1 KB mesajda p99 gecikme ölçülü ve raporlu; push.

**Kapsam dışı:** Ağ üzerinden veri yolu, kalıcı kuyruk.
