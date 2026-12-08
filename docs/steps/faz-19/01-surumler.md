# 01 — Sürümler: sunucu paket deposunu tanır

**Amaç:** Filo sunucusu cihazların çektiği imzalı depo indeksini okur; panelde paketler, sürümler, kanallar ve her sürümün kaç cihazda çalıştığı görünür. Dağıtım motorunun (02) temeli.

**Oku:** docs/FLEET.md; crates/edgeslot-tool/src/index.rs (`Index`, imzalı indeks); crates/edgeslot-tool/src/fetch.rs (`read_index`).

**Yapılacaklar**
- `serve --repo <url|klasör|oci://> --trust <dir>`: indeksi periyodik okur ve imzasını doğrular (edgeslot-tool kütüphanesi bağımlılık olarak; yeni dış bağımlılık yok).
- `GET /api/v1/releases`: paket → sürümler (kanal, arch, boyut, yayın zamanı) + nabızlardan "kaç cihazda çalışıyor / geri alındı".
- Panel: "Releases" sayfası (paket kartları, sürüm tablosu, cihaz dağılımı).

**Bitti sayılır:** API + panel; test: indeks okunur, sahte imzalı indeks reddedilir.

**Kapsam dışı:** Sürüm yükleme (repo add CLI'da kalır).
