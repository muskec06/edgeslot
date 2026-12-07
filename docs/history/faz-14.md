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

### faz-14/03-container-bagli-dosya — tamam (fa627a2)
- Ne var: compose.rs `Service.binds` (yalnız `./` kaynaklar, `:ro`/`read_only`); import.rs `Options.binds`, `copy_local`, container paketi `binds/<n>` + `--seed`; container-run `--seed ${SLOT_DIR}/binds/<n>:<yol>` → `seed()` (ilk açılışta $HOME/seed/<n>'e kopya, bind)
- Sonraki adımın kullanacağı: `Options.binds`; scripts/container_binds_check.py
- Çalıştır: `sudo python3 scripts/container_binds_check.py --out results/<ad>.json` (podman API soketi)
- Ölçüm (x86 kapsayıcı, podman): node-red bağlı klasördeki akışla "seeded" yanıtladı (3,0 s; ikinci koşu), container'ın yazdığı .config dosyaları ikinci açılışta duruyor. Kart: ölçülmedi
- Karar: D-125
- Açık/sorun: paket bağlantı (symlink) taşımıyor; yürütme biti kopyada düşer (0666); zigbee2mqtt container yolunda `devices` reddi sürüyor

### faz-14/04-imaj-kaynagi — tamam (a8ddb71)
- Ne var: oci.rs `Client::send` 429/503 bekle-yeniden-dene (`BUSY_RETRIES`=4, `BUSY_WAIT_MAX`=60 s), tükenince sınırı anan hata; import.rs `blob_cache()`, `blob_cached`, `manifest_cached` (`EDGESLOT_BLOB_CACHE`); compose_survey.py önbelleği varsayılan açar
- Sonraki adımın kullanacağı: `EDGESLOT_BLOB_CACHE`; `EDGESLOT_REGISTRY_AUTH` (zaten vardı, token isteğinde de kullanılır)
- Çalıştır: `cargo test -p edgeslot-tool --test oci image_pulls`
- Ölçüm: sahte kayıt (x86): 3 kez 429 sonrası aktarım tamam; önbellekle ikinci aktarım 0 blob GET (ilk 2). Kart: ölçülmedi
- Karar: D-126
- Ek: supervisor.rs spawn ETXTBSY'de 10 ms aralıkla en çok 50 kez yeniden dener (sandbox testindeki yarış)
- Açık/sorun: Docker Hub manifest isteklerini sayar (etiket isteği yine gider); container yolunun çekmesi podman'ın (registries.conf); önbellek budanmaz
