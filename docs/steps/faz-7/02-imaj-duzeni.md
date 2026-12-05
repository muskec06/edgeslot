# 02 — İmaj dosya düzeni: volume ve /etc yapılandırması

**Amaç:** faz-6/05 toplu denemesinde 20 imajdan 15'i seçenek istedi; çoğunun nedeni imajın dosya
düzeni: yazılabilir volume (prometheus, loki, mosquitto), argümanda adı geçmeyen /etc yapılandırması
(telegraf, vector, nginx), kullanıcı veritabanından ev dizini (influxdb).

**Oku:** crates/edgeslot-tool/src/import.rs; docs/DOCKER.md "The 20 convertible images";
results/2026-12-05-import-batch.json.

**Yapılacaklar**
- İmaj volume'ları: argüman/env/kopyalanan yapılandırmada geçen volume yolunu `$HOME/<ad>` (iş klasörü)
  ile değiştir (`${HOME}` genişletmesi veya göreli yol); not yaz.
- Programın varsayılan yapılandırma yolu (`/etc/<prog>/...`) imajda varsa ve argüman yoksa: dosyayı taşı,
  bilinen bayrakla (`--config`, `-c`) adını ver; yalnızca imajın Cmd/Entrypoint'inde bayrak yoksa ve
  program `--help` çıktısında o bayrağı gösteriyorsa (x86'da çalıştırarak).
- influxdb türü: `HOME`'dan okumayan programlar için not; gerekirse `--arg`.
- `import_batch.py` yeniden: değişikliksiz çalışan sayısı.

**Bitti sayılır:** Değişikliksiz çalışan imaj sayısı ölçülü ve 5'ten fazla; düzeltmeler testli.

**Kapsam dışı:** Yorumlanan imajlar; 1024 altı port (03).
