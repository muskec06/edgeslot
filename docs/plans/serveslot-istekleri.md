# Serveslot'tan gelen çekirdek değişiklikleri (dal: serveslot/e1-e2a)

Serveslot (muskec06/serveslot) Edgeslot çekirdeğini sabit rev ile kullanır (Serveslot D-003). Bu dal,
Edgeslot'un etkin oturumunun main'ine dokunmadan açıldı; main'e birleştirmek Edgeslot oturumunun/kullanıcının
kararıdır. Küçük kart varsayılanları değişmez.

## E-1 — büyük kayıt ve konu başına kapasite (bu dalda)
- `MAX_RECORD_SIZE` 64 KiB → 64 MiB; yayıncı girdisinde isteğe bağlı `capacity` (2'nin kuvveti, 2..=1024);
  `record_size × capacity` ≤ 1 GiB; abonede `capacity` hata. Varsayılan kapasite aynı (`default_capacity`).
- `bus::Topic::create(name, record_size, capacity)`; halkayı yayıncının kapasitesi belirler.
- Canlı güncellemede kapasite değişirse "restart edgeslotd to apply".
- Protokol değişmedi (GRANTED zaten record_size/capacity taşıyor); C/Python SDK etkilenmez.

## E-2 — kopyasız okuma + kayıpsız kip (uygulandı, dal serveslot/e1-e2a)
Halkayı yerinde okumak (`&[u8]` vermek) ancak yayıncı o yuvaya okunurken yazmıyorsa sağlamdır; kayıplı kipte
yayıncı tur atıp yazabilir, bu da Rust açısından veri yarışıdır. Bu yüzden E-2 = kayıpsız kip + ödünç okuma:
- Yayıncı manifesti: `lossless = true`; yayıncı en yavaş abonenin bıraktığı yuvaya kadar yazar, sonra bekler.
- Sinyal sayfası (zaten 4 KiB'a yuvarlanıyor) aboneler için imleç dizisi taşır (`u64 released`); abone dizinini
  çalışma zamanı GRANTED'de verir (protokol sürümü 4) ve eklenti yeniden başlayınca imleci sıfırlar
  (ölü abone yayıncıyı sonsuza dek durdurmasın).
- SDK: `Subscriber::recv_with(|&[u8]| ..)` yalnız kayıpsız konularda; C `es_recv_ptr/es_release`, Python
  `memoryview`. Serveslot ölçümü: shm-inplace yolu, 1 MB'ta 4 tüketicide halkanın ~1.5 katı (dagitim.json).
