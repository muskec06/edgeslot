# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-1/07-faz1-kapisi
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-03-faz-1-ara-2.md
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
| [06c-kisitli-kaynak](steps/faz-1/06c-kisitli-kaynak.md) | tamam | 89d6042 |
| [06d-dayaniklilik](steps/faz-1/06d-dayaniklilik.md) | tamam | 4078450 |
| [07-faz1-kapisi](steps/faz-1/07-faz1-kapisi.md) | bekliyor | |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- faz-1/06: kartta `EDGESLOT_BIN=<armv7 statik ikililer> bash scripts/board_run.sh docker-karsilastirma` (docker.io kurulu); x86 sonucu: results/2026-12-03-x86-docker-compare.json.
- faz-1/01b: BeagleBone elde olunca tek komutluk koşu (D-031: şimdilik ertelendi). Kart modeli (Black/Green/AI…) ve işletim sistemi sürümü bilinirse STATUS'a yazılsın.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-1/06b-cok-mimari-ve-vm — tamam (d86fc14)
- Ne var: sandbox.rs (`seccomp_filter` → ABI başına `section`), sandbox_tables.rs (üretilmiş; scripts/gen_seccomp_tables.py), scripts/vm_run.sh, check.sh'ta x86_64/i686 derleme + i686 testleri
- Sonraki adımın kullanacağı: `bash scripts/vm_run.sh armv7 --mem 128 --out <json>`
- Çalıştır: `bash scripts/vm_run.sh <armv7|aarch64>` (~10 dk, emülasyon)
- Ölçüm: qemu-system VM (kart değil), 5.10 çekirdek: tüm testler yeşil; daemon RSS armv7 732/892 KB, aarch64 808/972 KB (1/10 eklenti); Landlock yok, seccomp/ns/cgroup v2 var. Kart: ölçülmedi
- Karar: D-045, D-046, D-047
- Açık/sorun: VM'de loopback init'te açılmalı (yapıldı); i686 çalışma zamanı x86_64 eklentileri artık çalıştırıyor

### faz-1/06c-kisitli-kaynak — tamam (89d6042)
- Ne var: supervisor.rs (`PLUGIN_OOM_SCORE_ADJ`, `protect_from_oom_killer`), tests/supervisor.rs `system_oom_kills_plugin_not_runtime` (yalnız `EDGESLOT_OOM_TEST`), vm_run.sh (busybox'lı küçük kök, xz)
- Sonraki adımın kullanacağı: `Supervisor::status()` (restarts, last_exit); VM'de tek komut `bash scripts/vm_run.sh armv7 --mem 128`
- Çalıştır: `bash scripts/vm_run.sh armv7 --mem 128 --out <json>`
- Ölçüm: qemu-system VM (kart değil), 1 CPU: armv7 512 MB ve 128 MB, aarch64 512 MB — tüm testler yeşil; sistem OOM'da çekirdek yalnız hog eklentisini öldürdü; daemon RSS 732 KB (armv7). Kart: ölçülmedi
- Karar: D-048
- Açık/sorun: köprünün broker kopukluğu/disk kuyruğu testi VM'de de geçti; ayrı bir uzun kopukluk koşusu 06d'de

### faz-1/06d-dayaniklilik — tamam (4078450)
- Ne var: bulandırma testleri (proto msg.rs, edgeslotd tests/fuzz.rs, modbus-reader tests/fuzz.rs, mqtt-bridge tests/fuzz.rs, sdk ring `garbage_ring_never_panics_a_subscriber`); scripts/soak.py; chain-stage `tally`; board_run.sh `soak`
- Sonraki adımın kullanacağı: `python3 scripts/soak.py --seconds N --out <json>`; `EDGESLOT_FUZZ_ITERS` uzun bulandırma
- Çalıştır: `python3 scripts/soak.py --seconds 300`
- Ölçüm: x86 bulut (kart değil) 1500 sn, 203 öldürme: daemon RSS 3040→3084 KB, fd 18 sabit, zombi 0, 3 eklenti ayakta. Kart: ölçülmedi
- Bulunan hatalar: kuyruk uzunluğu 32-bit taşması; halka sıra no taşması (kötü niyetli yayıncı) — ikisi de düzeltildi, testli
- Açık/sorun: sdks testi check'in armv7 qemu-user aşamasında bir kez takıldı (C abone veri almadı), 23 tekrarda yeniden üretilemedi
