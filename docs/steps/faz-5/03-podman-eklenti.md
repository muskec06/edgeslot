# 03 — podman eklentisi: yorumlanan imajlar

**Amaç:** Dönüşmeyen imajları (Node.js, JVM, Erlang) D-060 yoluyla çalıştırmak: podman ile başlatılan
konteyner sıradan bir eklenti gibi izlenir, yeniden başlatılır, güncellenir.

**Oku:** docs/DECISIONS.md D-060, D-068; docs/MANIFEST.md.

**Yapılacaklar**
- `examples/podman-run` eklentisi (ayrı crate, çekirdeğe podman bağımlılığı girmez): manifestteki imajı
  `podman run --rm` ile başlatır, sinyalleri iletir, çıkış kodunu döndürür.
- `edgeslot import`, yorumlanan imajda isteğe bağlı olarak bu eklentiyi kullanan paket üretir (`--podman`).
- Test: podman yoksa açık hata; varsa node-red veya zigbee2mqtt bir sanal cihazda.

**Bitti sayılır:** bir yorumlanan imaj podman eklentisiyle çalışıyor, çökünce yalnız o yeniden başlıyor.

**Kapsam dışı:** Kendi konteyner motoru (D-060).
