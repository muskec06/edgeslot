# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-14/05-arm-yerel-faz14
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-07-faz-14-ara-1.md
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
| [03-container-bagli-dosya](steps/faz-14/03-container-bagli-dosya.md) | tamam | (fa627a2) |
| [04-imaj-kaynagi](steps/faz-14/04-imaj-kaynagi.md) | tamam | (bu commit) |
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

### faz-14/03-container-bagli-dosya — tamam (fa627a2)
- Ne var: compose.rs `Service.binds` (yalnız `./` kaynaklar, `:ro`/`read_only`); import.rs `Options.binds`, `copy_local`, container paketi `binds/<n>` + `--seed`; container-run `--seed ${SLOT_DIR}/binds/<n>:<yol>` → `seed()` (ilk açılışta $HOME/seed/<n>'e kopya, bind)
- Sonraki adımın kullanacağı: `Options.binds`; scripts/container_binds_check.py
- Çalıştır: `sudo python3 scripts/container_binds_check.py --out results/<ad>.json` (podman API soketi)
- Ölçüm (x86 kapsayıcı, podman): node-red bağlı klasördeki akışla "seeded" yanıtladı (3,0 s; ikinci koşu), container'ın yazdığı .config dosyaları ikinci açılışta duruyor. Kart: ölçülmedi
- Karar: D-125
- Açık/sorun: paket bağlantı (symlink) taşımıyor; yürütme biti kopyada düşer (0666); zigbee2mqtt container yolunda `devices` reddi sürüyor

### faz-14/04-imaj-kaynagi — tamam (bu commit)
- Ne var: oci.rs `Client::send` 429/503 bekle-yeniden-dene (`BUSY_RETRIES`=4, `BUSY_WAIT_MAX`=60 s), tükenince sınırı anan hata; import.rs `blob_cache()`, `blob_cached`, `manifest_cached` (`EDGESLOT_BLOB_CACHE`); compose_survey.py önbelleği varsayılan açar
- Sonraki adımın kullanacağı: `EDGESLOT_BLOB_CACHE`; `EDGESLOT_REGISTRY_AUTH` (zaten vardı, token isteğinde de kullanılır)
- Çalıştır: `cargo test -p edgeslot-tool --test oci image_pulls`
- Ölçüm: sahte kayıt (x86): 3 kez 429 sonrası aktarım tamam; önbellekle ikinci aktarım 0 blob GET (ilk 2). Kart: ölçülmedi
- Karar: D-126
- Ek: supervisor.rs spawn ETXTBSY'de 10 ms aralıkla en çok 50 kez yeniden dener (sandbox testindeki yarış)
- Açık/sorun: Docker Hub manifest isteklerini sayar (etiket isteği yine gider); container yolunun çekmesi podman'ın (registries.conf); önbellek budanmaz
