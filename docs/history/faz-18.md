# Faz 18 — eski devir notları

### faz-18/01-kapsam — tamam (9a1b1ac)
- Ne var: yön değişimi D-137 (ürün = filo yönetimi: kayıt, izleme, OTA, uzaktan config, panel, demo), D-138 (edgeslot-fleet teknik seçimleri); PROJECT §8 "Ürün yönü" (Faz 18–20); docs/steps/faz-18/02..06 yeniden yazıldı (eski Docker/sınır taslağı silindi, Delegate düzeltmesi Faz 20 kurulum adımına)
- Sonraki adımın kullanacağı: D-138 (std HTTP, JSON deposu, gömülü panel, Ed25519 cihaz anahtarı)
- Karar: D-137, D-138
- Açık/sorun: install.sh birimi `Delegate=` vermiyor (Faz 20 tek satır kurulum adımı)

### faz-18/02-filo-sunucusu — tamam (6061dcf)
- Ne var: crates/edgeslot-fleet (`serve`, `admin token`); http.rs (std HTTP/1.1, iş parçacığı havuzu, keep-alive, başlık 16 KiB/gövde 1 MiB, chunked 411), store.rs (`Store`/`Tx`/`Record`: kayıt başına JSON + atomik yazma, events.jsonl), api.rs (`App::handle`, operatör jetonu Bearer/`esf_session` çerezi, /healthz, /api/v1/info|events|tokens); docs/FLEET.md; check.sh dört hedefte derliyor
- Sonraki adımın kullanacağı: `Record` trait'i (devices/enroll için yeni tablo), `App::operator_api`, `Tx::event(kind, device, actor, msg)`
- Çalıştır: `edgeslot-fleet admin token --data D` → `edgeslot-fleet serve --data D`
- Ölçüm (x86 kapsayıcı, musl, boşta): RSS 664 kB; aarch64 ikili 542 KB. Kart: ölçülmedi
