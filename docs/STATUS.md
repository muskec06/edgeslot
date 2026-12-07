# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-14/04-imaj-kaynagi
**Rapor sayacı:** 3/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-07-faz-13-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM), Faz 12 (2026-12-07, x86 + aarch64 bulut VM), Faz 13 (2026-12-07, x86 + aarch64 bulut VM)

## Fazlar

| Faz | Ad | Adım | Durum |
| --- | --- | --- | --- |
| 0 | Çekirdek kanıtı | 7 | tamam |
| 1 | Gerçek kart, gerçek protokol | 11 | tamam (sanal; kart ölçülmedi) |
| 2 | Paket ve güncelleme | 7 | tamam (sanal; kart ölçülmedi) |
| 3 | Yayın | 6 | tamam (sanal; yayın yapılmadı, D-062) |
| 4 | Depo, sanal kart v2, Docker içe aktarma | 9 | tamam (sanal; kart ölçülmedi) |
| 5 | glibc/podman imajları, ajan belleği, gerçek init | 6 | tamam (sanal; kart ölçülmedi) |
| 6 | Fark güncellemesi, OCI ajanı, durum raporu, import eksikleri | 7 | tamam (sanal; kart ölçülmedi) |
| 7 | İmaj düzeni, düşük port, OCI farkı | 9 | tamam (sanal; kart ölçülmedi) |
| 8 | İmaj görünümü, import denemesi, pull farkı, ARM öykünmesi | 6 | tamam (sanal + ARM öykünme/VM; kart ölçülmedi) |
| 9 | Paket bağları, kök olmayan görünüm, yerel ARM ölçümü, config yardımı | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 10 | Başlatma sırası, compose, ayrı kullanıcı, veri bağlama | 6 | tamam (x86; kart ölçülmedi) |
| 11 | Compose adları, kök olmayan /dev, giriş betiği env, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 12 | Hazır işareti, AppArmor profili, gerçek compose, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 13 | Compose podman yolu, giriş betiği kurulumu, devices, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 14 | Container soket izni, bağlı dosyalar, imaj çekme sınırı, ARM ölçümü | 6 | aktif (D-123) |

## Faz 14

**Container soket izni, container'a bağlı dosyalar, imaj çekme sınırı, ARM ölçümü (D-123). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-14/01-kapsam.md) | tamam | (d3a5009) |
| [02-container-soket](steps/faz-14/02-container-soket.md) | tamam | (5e10641) |
| [03-container-bagli-dosya](steps/faz-14/03-container-bagli-dosya.md) | tamam | (bu commit) |
| [04-imaj-kaynagi](steps/faz-14/04-imaj-kaynagi.md) | bekliyor |  |
| [05-arm-yerel-faz14](steps/faz-14/05-arm-yerel-faz14.md) | bekliyor |  |
| [06-faz14-kapisi](steps/faz-14/06-faz14-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-14/02-container-soket — tamam (5e10641)
- Ne var: manifest.rs `Needs.engine`, `ENGINE_AT` (/dev/engine.sock), `ENGINE_ENV`; supervisor.rs soketi özel /dev'e DevNode ile bağlar, grubunu ekler; container-run `EDGESLOT_ENGINE_SOCKET` varsayılanı ve `denied()` tanısı; import.rs container paketi `[needs] engine` yazar (`--socket` yok)
- Sonraki adımın kullanacağı: `[needs] engine`; container_package (bağlı dosyalar 03'te buraya)
- Çalıştır: `cargo test -p edgeslotd --test devices engine` (kök)
- Ölçüm: neden aarch64 VM'de bulundu: /run/podman root 0700 (results/2026-12-07-engine-socket-aarch64-native.txt); düzeltmeyle VM survey 4 aktarıldı 4 çalışıyor, grafana 3000 podman'dan (önce 3). Kart: ölçülmedi
- Karar: D-124
- Açık/sorun: soketin kendi modu operatörde (survey 666 yapıyor; gerçek kurulumda SocketGroup); node-red VM'de 429

### faz-14/03-container-bagli-dosya — tamam (bu commit)
- Ne var: compose.rs `Service.binds` (yalnız `./` kaynaklar, `:ro`/`read_only`); import.rs `Options.binds`, `copy_local`, container paketi `binds/<n>` + `--seed`; container-run `--seed ${SLOT_DIR}/binds/<n>:<yol>` → `seed()` (ilk açılışta $HOME/seed/<n>'e kopya, bind)
- Sonraki adımın kullanacağı: `Options.binds`; scripts/container_binds_check.py
- Çalıştır: `sudo python3 scripts/container_binds_check.py --out results/<ad>.json` (podman API soketi)
- Ölçüm (x86 kapsayıcı, podman): node-red bağlı klasördeki akışla "seeded" yanıtladı (3,0 s; ikinci koşu), container'ın yazdığı .config dosyaları ikinci açılışta duruyor. Kart: ölçülmedi
- Karar: D-125
- Açık/sorun: paket bağlantı (symlink) taşımıyor; yürütme biti kopyada düşer (0666); zigbee2mqtt container yolunda `devices` reddi sürüyor
