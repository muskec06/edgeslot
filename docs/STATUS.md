# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-1/06c-kisitli-kaynak
**Rapor sayacı:** 2/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-03-faz-1-ara.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86)

## Fazlar

| Faz | Ad | Adım | Durum |
| --- | --- | --- | --- |
| 0 | Çekirdek kanıtı | 7 | tamam |
| 1 | Gerçek kart, gerçek protokol | 7 | aktif |
| 2 | Paket ve güncelleme | — | adımlar Faz 1 kapısında yazılır |
| 3 | Yayın | — | bekliyor |
| 4 | Filo yönetimi | — | bekliyor |

## Faz 1

**Kart: BeagleBone (armv7, D-029) — şimdilik yok, kanıt kartsız toplanıyor (D-045). [KART] adımlarında oturum kurulumu hazırlar, push eder ve durur; koşuyu kullanıcı yapar.**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01a-emulator-kosusu](steps/faz-1/01a-emulator-kosusu.md) | tamam | 313967d |
| [01b-kart-kurulumu](steps/faz-1/01b-kart-kurulumu.md) | ertelendi (kart yok) | |
| [02-modbus-eklentisi](steps/faz-1/02-modbus-eklentisi.md) | tamam | 1ac2174 |
| [03-mqtt-koprusu](steps/faz-1/03-mqtt-koprusu.md) | tamam | 0c4f160 |
| [04-kisit-katmani](steps/faz-1/04-kisit-katmani.md) | tamam | 059ad5e |
| [05-c-ve-python-sdk](steps/faz-1/05-c-ve-python-sdk.md) | tamam | 8ba947b |
| [06-docker-karsilastirma](steps/faz-1/06-docker-karsilastirma.md) | ertelendi (x86 tamam, kart yok) | 0106bff |
| [06b-cok-mimari-ve-vm](steps/faz-1/06b-cok-mimari-ve-vm.md) | tamam | d86fc14 |
| [06c-kisitli-kaynak](steps/faz-1/06c-kisitli-kaynak.md) | bekliyor | |
| [06d-dayaniklilik](steps/faz-1/06d-dayaniklilik.md) | bekliyor | |
| [07-faz1-kapisi](steps/faz-1/07-faz1-kapisi.md) | bekliyor | |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- faz-1/06: kartta `EDGESLOT_BIN=<armv7 statik ikililer> bash scripts/board_run.sh docker-karsilastirma` (docker.io kurulu); x86 sonucu: results/2026-12-03-x86-docker-compare.json.
- faz-1/01b: BeagleBone elde olunca tek komutluk koşu (D-031: şimdilik ertelendi). Kart modeli (Black/Green/AI…) ve işletim sistemi sürümü bilinirse STATUS'a yazılsın.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-1/05-c-ve-python-sdk — tamam (8ba947b)
- Ne var: sdk/c/edgeslot.h (`es_init`, `es_publish/subscribe`, `es_send/recv`, `es_device_fd`, `es_connect`), sdk/python/edgeslot.py (`Client`, `Topic.send/recv`), examples/c/counter.c, examples/python/counter.py, docs/PROTOCOL.md (64 satır); tests/sdks.rs
- Sonraki adımın kullanacağı: C eklentisi `cc -I sdk/c`; Python dosyaları eklenti klasöründe olmalı (Landlock)
- Çalıştır: `cargo test -p edgeslotd --test sdks` (cc/python3 yoksa SKIP)
- Ölçüm: 1500 kayıt @2 kHz, üç yönde boşluk 0, kayıp 0 (x86)
- Karar: D-042, D-043
- Açık/sorun: Python bekleyen sayacı atomik değil (en çok 50 ms gecikme); C SDK armv7'de derlenmedi (kartta/çapraz C derleyicisi yok)

### faz-1/06-docker-karsilastirma — yarım (0106bff)
- Ne var: crates/edgeslot-bench/src/bin/chain-stage.rs (src/filter/sink; veri yolu ya da Unix soketi), scripts/docker_compare.py, board_run.sh `docker-karsilastirma`, README tablosu
- Çalıştır: `sudo python3 scripts/docker_compare.py` (docker gerekli)
- Ölçüm: x86 bulut (kart değil): bellek 2.3 vs 200 MB RSS (dockerd+containerd tek başına 168 MB), ilk kayda 8 vs 473 ms, p99 357 vs 430 µs, disk 1.3 vs 235 MB
- Karar: D-044
- Kalan: BeagleBone'da koşu (armv7 statik ikililer + docker.io) ve README'ye kart sütunu

### faz-1/06b-cok-mimari-ve-vm — tamam (d86fc14)
- Ne var: sandbox.rs (`seccomp_filter` → ABI başına `section`), sandbox_tables.rs (üretilmiş; scripts/gen_seccomp_tables.py), scripts/vm_run.sh, check.sh'ta x86_64/i686 derleme + i686 testleri
- Sonraki adımın kullanacağı: `bash scripts/vm_run.sh armv7 --mem 128 --out <json>`
- Çalıştır: `bash scripts/vm_run.sh <armv7|aarch64>` (~10 dk, emülasyon)
- Ölçüm: qemu-system VM (kart değil), 5.10 çekirdek: tüm testler yeşil; daemon RSS armv7 732/892 KB, aarch64 808/972 KB (1/10 eklenti); Landlock yok, seccomp/ns/cgroup v2 var. Kart: ölçülmedi
- Karar: D-045, D-046, D-047
- Açık/sorun: VM'de loopback init'te açılmalı (yapıldı); i686 çalışma zamanı x86_64 eklentileri artık çalıştırıyor
