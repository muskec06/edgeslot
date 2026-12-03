# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-1/01a-emulator-kosusu
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-03-faz-0-faz-sonu.md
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

**Kart: BeagleBone (armv7, D-029). [KART] adımlarında oturum kurulumu hazırlar, push eder ve durur; koşuyu kullanıcı yapar.**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01a-emulator-kosusu](steps/faz-1/01a-emulator-kosusu.md) | bekliyor | |
| [01b-kart-kurulumu](steps/faz-1/01b-kart-kurulumu.md) | ertelendi (kart yok) | |
| [02-modbus-eklentisi](steps/faz-1/02-modbus-eklentisi.md) | bekliyor | |
| [03-mqtt-koprusu](steps/faz-1/03-mqtt-koprusu.md) | bekliyor | |
| [04-kisit-katmani](steps/faz-1/04-kisit-katmani.md) | bekliyor | |
| [05-c-ve-python-sdk](steps/faz-1/05-c-ve-python-sdk.md) | bekliyor | |
| [06-docker-karsilastirma](steps/faz-1/06-docker-karsilastirma.md) | bekliyor | |
| [07-faz1-kapisi](steps/faz-1/07-faz1-kapisi.md) | bekliyor | |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- faz-1/01b: BeagleBone elde olunca tek komutluk koşu (D-031: şimdilik ertelendi). Kart modeli (Black/Green/AI…) ve işletim sistemi sürümü bilinirse STATUS'a yazılsın.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-0/05-yetki-fd — tamam (df4c239)
- Ne var: edgeslotd/src/devices.rs (`DeviceProvider`, `KernelDevices`, `FakeDevices`, `open_all`, gpio_cdev), supervisor.rs (`private_dev`, `probe_mount_namespace`, `RunAs`, `Isolation`, `Supervisor::with_devices`), proto `Msg::Device` + fake.rs; SDK devices.rs (`Serial`, `I2c`, `Gpio`, `Client::{serial,i2c,gpio}`), sys.rs (ioctl'ler); tests/devices.rs.
- Sonraki adımın kullanacağı: `Supervisor::isolation()`, `Config { hide_dev, run_as }`; 06 bellek ölçümünde eklenti başına ek maliyet (ctl + log iş parçacığı, 64 KB yığın).
- Çalıştır: `cargo test -p edgeslotd --test devices` (root ile tam; root değilse ret testi SKIP)
- Ölçüm: aarch64 edgeslotd 699 600 bayt.
- Karar: D-021…D-025 (fd ile aygıt, I2C veri yolu düzeyi, mount ad alanı, nobody, gpio-cdev v2).
- Açık/sorun: Gerçek I2C/GPIO arka ucu bulutta denenemedi (aygıt yok) → Faz 1 kartta. CI'da ret testi `sudo` adımıyla koşar; ilk CI sonucunda doğrulanacak.


### faz-0/06-ayak-izi — tamam (d3c4393, CI düzeltmeleri 8261244, 87dc744)
- Ne var: edgeslot-bench footprint.rs (gerçek daemon + N boşta `hello-plugin --idle`: RSS/PSS, açılış, boşta CPU), `--quick` eşikleri check.sh'te (D-026), `--out`; scripts/size_matrix.sh; docs/OLCUM.md (yöntem + Docker karşılaştırma yöntemi); README ölçüm tablosu; results/2026-12-03-x86-faz0.json.
- Sonraki adımın kullanacağı: `target/release/edgeslot-bench [--quick] --out <json>`; kapı betiği bu JSON'u okuyabilir.
- Çalıştır: `cargo run -p edgeslot-bench --release -- --out results/<tarih>-<ad>.json`
- Ölçüm (x86 bulut VM, kart DEĞİL): boşta daemon RSS 2.6 MB (1 eklenti) / 3.0 MB (10) / 4.1 MB (50), eklenti başına +32 KB; açılış 5/12/116 ms; gecikme p50 38 µs, p99 143 µs; aarch64 ikili 700 KB (cargo varsayılanı 5.7 MB).
- Karar: D-026, D-027.
- Açık/sorun: CI'da iki gerçek hata yakalandı ve düzeltildi: miras CLOEXEC'siz fd'lerin eklentiye sızması; nobody'nin ikiliye erişememesi (yol izinleri — kurulumda dikkat). Kartta ölçüm Faz 1.

### faz-0/07-faz0-kapisi — tamam (a87c120)
- Ne var: examples/chain/{sensor,filter,logger} + slots/; scripts/gate_faz0.py (6 denetim, root gerekir); scripts/board_run.sh (`faz0`); faz raporu docs/reports/2026-12-03-faz-0-faz-sonu.md; results/2026-12-03-x86-gate-faz0.json.
- Sonraki adımın kullanacağı: `bash scripts/board_run.sh faz0` (kartta bench + kapı).
- Çalıştır: `sudo python3 scripts/gate_faz0.py`
- Ölçüm: kapı x86 bulutta 5/5 koşu yeşil; zincirle boşta daemon RSS 2 960 KB (x86, kart değil).
- Karar: D-028 devam, D-029 BeagleBone (armv7), D-030 Modbus; Faz 1 adım dosyaları BeagleBone'a göre güncellendi (kartta derleme yok, Landlock eksik olabilir, Docker bellek baskısı).
