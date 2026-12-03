# 06 — Docker ile karşılaştırma [KART]

**Amaç:** Projenin ana iddiasını aynı kartta, aynı iş yüküyle ölçmek.

**Oku:** Faz 0/06 yöntem notu; results/ son kart dosyası.

**Yapılacaklar**
- BeagleBone ~512 MB: dockerd+containerd kendi başına belleğin büyük kısmını alabilir; bu da
  sonuçtur, gizlenmez. Docker armv7 paketi (Debian `docker.io`) kullanılır.
- Aynı üç işlik zincir Docker ile (alpine tabanlı, konteynerler arası MQTT ya da Unix soketi).
- Ölçüm: toplam bellek, açılış süresi, mesaj gecikmesi, disk kullanımı, güncelleme boyutu.
- `scripts/board_run.sh docker-karsilastirma`; kullanıcıdan kartta koşu iste. DUR.
- Sonucu dürüstçe yaz: nerede kazanç var, nerede yok.

**Bitti sayılır:** Karşılaştırma sonucu repoda ve README tablosunda.

**Kapsam dışı:** Wasm/Ocre karşılaştırması (isteğe bağlı, sonra).
