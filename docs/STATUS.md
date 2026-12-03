# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-0/07-faz0-kapisi
**Rapor sayacı:** 2/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-03-faz-0-ara.md
**Tamamlanan fazlar:** yok

## Fazlar

| Faz | Ad | Adım | Durum |
| --- | --- | --- | --- |
| 0 | Çekirdek kanıtı | 7 | aktif |
| 1 | Gerçek kart, gerçek protokol | 7 | bekliyor |
| 2 | Paket ve güncelleme | — | adımlar Faz 1 kapısında yazılır |
| 3 | Yayın | — | bekliyor |
| 4 | Filo yönetimi | — | bekliyor |

## Faz 0

**Faz 0 tümüyle x86 Linux'ta ve sahte aygıtlarla yürür; gerçek kart Faz 1'de gerekir (CLAUDE.md "Donanım kuralı").**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-iskelet](steps/faz-0/01-iskelet.md) | tamam | 9018444 |
| [02-manifest](steps/faz-0/02-manifest.md) | tamam | 5155c5c |
| [03-surec-yoneticisi](steps/faz-0/03-surec-yoneticisi.md) | tamam | 04e7971 |
| [04-veri-yolu](steps/faz-0/04-veri-yolu.md) | tamam | 734ac14 |
| [05-yetki-fd](steps/faz-0/05-yetki-fd.md) | tamam | df4c239 |
| [06-ayak-izi](steps/faz-0/06-ayak-izi.md) | tamam | d3c4393 |
| [07-faz0-kapisi](steps/faz-0/07-faz0-kapisi.md) | bekliyor | |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Faz 1 başlamadan: hangi kart(lar) elde var (Raspberry Pi modeli / BeagleBone)?

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-0/04-veri-yolu — tamam (734ac14)
- Ne var: edgeslot-proto (msg.rs `Msg` kodlama, wire.rs `send/recv` + SCM_RIGHTS, layout.rs halka düzeni); edgeslot-sdk (`Client::from_env`, `Publisher::send/send_with`, `Subscriber::recv/try_recv/recv_timeout/lost`, map.rs tek unsafe modül); edgeslotd bus.rs (`Bus`, `Topic::create`), control.rs (`serve`, `Grants`); edgeslot-bench.
- Sonraki adımın kullanacağı: `control::serve` (05'te aygıt isteği mesajı buraya), `wire::send(.., fds)`, `ChildSetup` (pre_exec).
- Çalıştır: `cargo run -p edgeslot-bench --release -- --quick`
- Ölçüm: x86 bulut (4 vCPU Xeon 2.1 GHz), 1 KB: p50 41.6 µs, p99 178 µs, max 3.2 ms (20 000 mesaj, 200 µs aralık, kayıp 0); akış 1 528 MB/s, %9.9 kayıp (yazar okurdan hızlı). Kartta ölçülmedi.
- Karar: D-017…D-020 (futex, salt-okunur halka, SEQPACKET + fd env, kopya modeli).
- Açık/sorun: Rapor: docs/reports/2026-12-03-faz-0-ara.md.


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
