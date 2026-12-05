# 05 — İçe aktarma eksikleri

**Amaç:** Faz 5'te kalan açıklar: env içindeki imaj yolları (SSL_CERT_FILE) taşınmıyor; glibc programın
çalışma anında açtığı kütüphaneler (NSS, iconv) taranmıyor; 1024 altı port.

**Oku:** crates/edgeslot-tool/src/import.rs; docs/DOCKER.md.

**Yapılacaklar**
- `${SLOT_DIR}` genişletmesini `[env]` değerlerine de uygula (MANIFEST.md, test); imaj yolu olan env değerini taşı.
- glibc'de `--lib <ad>` ve bilinen NSS kütüphaneleri; 26 imajlık araştırmanın dönüşen 20'si için toplu
  import + çalıştırma denemesi (x86), sonuç tablosu.

**Bitti sayılır:** 20 imajın kaçının değişiklik istemeden çalıştığı ölçülü, DOCKER.md'de.

**Kapsam dışı:** Yorumlanan imajlar (container-run yolu var).
