# Değişmiş kararlar (arşiv)

DECISIONS.md 60 satırı geçince değişmiş kararlar buraya taşınır.

| No | Tarih | Adım | Karar | Gerekçe |
| --- | --- | --- | --- | --- |
| D-064 | 2026-12-04 | faz-3/06 | Edgeslot Faz 4 (filo yönetimi) ertelendi; Edgeslot bakımda, ortak çekirdek ayrı crate'lere ayrılır; D-006 gelir modeli Hostslot ürün kararında yeniden ele alınır | Öncelik Hostslot; kart ölçümü zamanı belirsiz → D-065 ile değişti |
| D-069 | 2026-12-04 | faz-4/03 | Depo aktarımı yalnızca http:// ve yerel klasör (std ile küçük HTTP/1.1 istemcisi; aralıklı istekle sürdürme); https şimdilik yok | Bütünlük imzalı dizin + sha256 + paket imzasından; TLS bağımlılığı ve boyutu gerekmeden → D-071 ile değişti |
| D-068 | 2026-12-04 | faz-4/01 | Docker imajı → .slot yalnızca statik ve musl-dinamik imajlar için; yorumlanan, çok süreçli, root isteyen imajlar podman-eklenti yoluyla (D-060 korunur); dönüştürülebilirlik ölçülerek belirlenir (06) | Kök dosya sistemi kipi yok; tahmin değil ölçüm → D-080 ile değişti |
| D-006 | 2026-12-03 | planlama | Lisans Apache-2.0; ücretli katman filo yönetimi (Faz 4) | Bu pazarda para yönetim paneline ödeniyor → lisans kısmı D-101 ile değişti |
| D-089 | 2026-12-05 | faz-6/05 | `[env]` değerlerinde `${SLOT_DIR}`/`${ARCH}` genişletilir; import imaj dosyası adlayan Env değerini `files/` altına taşır; glibc'de NSS files/dns, libresolv, libgcc_s varsa paketlenir, diğerleri `--lib`; 1024 altı port için yetki verilmez (argümanla yüksek port) | 20 imajdan 5'i değişikliksiz çalışıyor; başarısızlıkların çoğu imajın dosya düzeni ve sandbox, dönüşüm değil; yetki vermek ayrı güvenlik kararı | port kısmı → D-092 ile değişti
| D-024 | 2026-12-03 | faz-0/05 | Root çalışma zamanında eklentiler varsayılan `nobody` (65534) olarak koşar; çalışma dizini ona chown edilir | Root eklenti /dev'i yeniden bağlayabilir, /proc üzerinden runtime fd'lerini alabilirdi → D-161 ile değişti |
