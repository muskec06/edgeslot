# 03 — container yoluna bağlı dosya/klasör

**Amaç:** D-120'de container paketine bağlı dosya/klasör geçmiyor; node-red `./data:/data`, zigbee2mqtt `./zigbee2mqtt-data:/app/data` ister.

**Oku:** compose.rs `volume`; import.rs `container_package`; container-run `--volume`.

**Yapılacaklar**
- Bağlı dosya/klasör pakete girer, kurulumda eklentinin iş klasörüne açılır, container-run onu bind eder.
- Test: bağlı config dosyasını okuyan container servisi (sahte motor ya da podman).

**Bitti sayılır:** Bağlı klasörlü compose servisi container yolunda paketleniyor ve dosyası container'da görünüyor (test).

**Kapsam dışı:** Paket dışı konak yolu bağlama (yetki sınırı D-049/D-080).
