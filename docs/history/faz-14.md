# Faz 14 — eski devir notları

### faz-14/01-kapsam — tamam (d3a5009)
- Ne var: D-123 (kapı: devam, kapsam taslaktaki gibi); Faz 13 tablosu ve notları docs/history/faz-13.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-14/02-container-soket.md; results/2026-12-07-compose-survey-container-aarch64-native.json (grafana `Permission denied`)
- Karar: filo paneli, yayın, kart yine ertelendi (kullanıcı kararı)

### faz-14/02-container-soket — tamam (5e10641)
- Ne var: manifest.rs `Needs.engine`, `ENGINE_AT` (/dev/engine.sock), `ENGINE_ENV`; supervisor.rs soketi özel /dev'e DevNode ile bağlar, grubunu ekler; container-run `EDGESLOT_ENGINE_SOCKET` varsayılanı ve `denied()` tanısı; import.rs container paketi `[needs] engine` yazar (`--socket` yok)
- Sonraki adımın kullanacağı: `[needs] engine`; container_package (bağlı dosyalar 03'te buraya)
- Çalıştır: `cargo test -p edgeslotd --test devices engine` (kök)
- Ölçüm: neden aarch64 VM'de bulundu: /run/podman root 0700 (results/2026-12-07-engine-socket-aarch64-native.txt); düzeltmeyle VM survey 4 aktarıldı 4 çalışıyor, grafana 3000 podman'dan (önce 3). Kart: ölçülmedi
- Karar: D-124
- Açık/sorun: soketin kendi modu operatörde (survey 666 yapıyor; gerçek kurulumda SocketGroup); node-red VM'de 429
