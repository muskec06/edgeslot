# 02 — Filo sunucusu çekirdeği ve protokol belgesi

**Amaç:** Filo ürününün omurgası: tek statik ikili `edgeslot-fleet` (yeni crate), std HTTP sunucusu, kalıcı JSON deposu, operatör API'si iskeleti. Protokol docs/FLEET.md'de.

**Oku:** docs/DECISIONS.md (D-137..), crates/edgeslot-tool/src/http.rs (istemci tarafı), docs/history/faz-4-filo-taslak/02-*.md (cihaz kimliği taslağı).

**Yapılacaklar**
- docs/FLEET.md (İngilizce): kavramlar (device, group, release, rollout, config), kimlik (Ed25519 cihaz anahtarı, kayıt jetonu), uç noktalar `/api/v1/...`, imzalı istek biçimi, hata gövdesi, sürüm alanı.
- crates/edgeslot-fleet: `serve --listen --data`; iş parçacığı havuzlu HTTP/1.1 (std TcpListener), yönlendirici, JSON gövde sınırı, erişim günlüğü.
- Depo: `data/` altında varlık başına JSON, atomik yazma (tmp + rename), açılışta yükleme; bellek içi indeks.
- Operatör kimliği: `edgeslot-fleet admin token` ile üretilen bearer jeton (sha256 özeti saklanır).
- `/healthz`, `/api/v1/info`; birim testleri (yönlendirme, gövde sınırı, depo yeniden yükleme).

**Bitti sayılır:** Sunucu açılıyor, jetonsuz API 401, jetonla 200; testler check.sh'de.

**Kapsam dışı:** Cihaz kaydı (03), panel (05), TLS (ters vekil, D-137).
