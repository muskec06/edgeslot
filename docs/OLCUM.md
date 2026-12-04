# Ölçüm yöntemi

Araç: `edgeslot-bench` (crates/edgeslot-bench). Gerçek `edgeslotd run` ikilisini ve gerçek
eklenti süreçlerini ölçer; süreç içi taklit yoktur.

## Ne ölçülür
| Metrik | Nasıl |
| --- | --- |
| Çalışma zamanı boşta bellek | `edgeslotd run` + N boşta eklenti (`hello-plugin --idle`); hepsi el sıkıştıktan 300 ms sonra `/proc/<pid>/smaps_rollup` Rss/Pss |
| Eklenti başına ek bellek | Daemon RSS'inin N=1 ile N=son arasındaki eğimi (KB/eklenti) + eklenti sürecinin kendi ortalama RSS/PSS'i |
| Açılış süresi | Daemon'un başlatılmasından her eklentinin günlüğünde `ready` (el sıkışma tamam) görülene kadar |
| Boşta CPU | Daemon utime+stime, 2 sn pencere |
| İkili boyutu | `target/release/edgeslotd` (x86_64, glibc) ve `target/aarch64-unknown-linux-musl/release/edgeslotd`; ayar etkisi `scripts/size_matrix.sh` |
| Mesaj gecikmesi | 1 KB kayıt, ayrı süreçlerde yayıncı/abone, 200 µs aralık; gönderim anı kayda yazılır (CLOCK_MONOTONIC), abone fark alır; p50/p99/max |
| Akış hızı | Aynı çift, aralıksız gönderim; abonenin aldığı MB/sn ve kayıp sayısı |

Kipler: `--quick` (N=1,10; 2 000 / 200 000 mesaj; eşik denetimi, check.sh'te) ve tam (N=1,10,50;
20 000 / 2 000 000 mesaj). `--out results/<tarih>-<ad>.json` JSON yazar.

Eşikler (`--quick`, x86): boşta daemon RSS ≤ 5 MB, p99 ≤ 20 ms (bulut gürültüsü), 10 eklentiyle
açılış ≤ 2 sn.

## Uyarılar
- x86 sayıları geliştirme makinesine aittir; kart sayısı yerine yazılmaz (CLAUDE.md).
- x86 ikilisi glibc'ye dinamik bağlı, kart ikilisi musl statik: RSS doğrudan karşılaştırılmaz.
- Bulut VM'inde gecikmenin kuyruğu (max) gürültülüdür; p99 bile tekrarda ±%30 oynar.

## Docker karşılaştırması (Faz 1/06'da kartta uygulanacak)
Amaç: aynı işi yapan "Docker tabanı" ile Edgeslot'u aynı kartta, aynı yükte kıyaslamak.
1. Aynı üç eklenti (sayaç → çarpan → yazıcı) iki biçimde: Edgeslot eklentisi ve her biri ayrı
   konteyner (alpine/musl statik ikili, `--network none`, veri yolu yerine Unix soketi veya
   MQTT — hangisi kullanılırsa açıkça yazılır).
2. Ölçümler kart başlangıcından temiz durumda, her biri 5 tekrar, medyan + min/max:
   - Sistem bellek artışı: `free -k` "used" farkı (servis kapalı → zincir çalışıyor, 30 sn sonra);
     ayrıca dockerd + containerd + shim süreçlerinin PSS toplamı ↔ edgeslotd + eklenti PSS toplamı.
   - Soğuk açılış: servis başlatma → üç eklentinin ilk mesajı.
   - Uçtan uca gecikme p50/p99 (aynı 1 KB kayıt, aynı aralık).
   - Disk: imaj/ikili boyutu (`docker image ls` ↔ ikili + manifest).
3. Sonuç `results/<tarih>-docker-karsilastirma.json`; kart modeli, çekirdek, Docker sürümü kayda girer.

## Sanal saha denemesi (Faz 3/04, `field-trial`)
Amaç: Modbus → MQTT zincirini saatlerce rastgele arıza ve güncellemeyle koşturmak.
1. Süreç içinde: sayacı 100 ms'de bir artan Modbus TCP cihazı + test broker'ı. Daemon altında imzalı
   slot olarak `meter` + `uplink`; çalışma zamanı da slot (`--runtime-root`), çıkarsa betik yeniden başlatır.
2. Her `--every` saniyede bir rastgele olay: meter/uplink öldürme, broker/cihaz kesintisi (20 sn),
   eklenti güncellemesi (iyi / çöken → geri alma), çalışma zamanı güncellemesi (iyi / bozuk → reddedilir /
   deneme sırasında ölen → geri alma). Her olayın beklenen sonucu denetlenir.
3. Veri: OK sayaç kayıtları arasında >1 s boşluk, veri kaybedebilen bir olayın penceresinde olmalı
   (broker kesintisi ve reddedilen çalışma zamanı kaybedemez). Sızıntı: ilk ve son beşte birlik örneklerin
   daemon RSS/fd medyanı (RSS ≤ +256 KB, fd ≤ +2).
4. `bash scripts/vm_run.sh armv7 --mem 128 --trial 21600 --out results/<tarih>-...-trial.json` (emülasyon).

## Sanal kart v2: gerçek çekirdek sürücüleri (Faz 4/02, `vm_devices.sh`)

`bash scripts/vm_devices.sh <armv7|aarch64> [--out f.json]` aygıt yolunu bellek içi sahte aygıtlar yerine
qemu-system VM'de gerçek Debian 5.10 sürücülerinden geçirir (çekirdek ve modüller Debian paketinden):

| Aygıt | Makine | Sürücü | Denetim (`devcheck` eklentisi) |
| --- | --- | --- | --- |
| Seri | virt | 8250 (PCI 16550) | ana makinede pty'de `modbus-sim rtu`; meter eklentisi 20 başarılı okuma, 0 hatalı çerçeve |
| Seri | vexpress-a15 (armv7) | PL011 (ikinci UART) | aynı |
| GPIO | virt | gpio-pl061 (karakter aygıtı) | çıkış hattı 1/0/1 yazılıp geri okunur |
| I2C | vexpress-a15 (armv7) | i2c-versatile + i2c-dev | 0x39'daki SiI9022 kimliği 0xb0; diğer veriyolunda boş adres NACK |

Sonuç: results/2026-12-04-qemu-system-{armv7,aarch64}-vm-devices.json (emülasyon; kart: ölçülmedi).
Sürücü yolunu sınar, zamanlama değil. Landlock 5.13 ile geldi, 5.10 çekirdekte yok; eklentiler uyarıyla çalışır.
