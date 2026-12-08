# Edgeslot — Proje Dokümanı

> Planlama: claude.ai sohbeti, 3 Aralık 2026. Plan değiştikçe bu dosya güncellenir.
> "Edgeslot" çalışma adıdır; marka/paket adı sorgusu yayın fazında yapılır.

## 1. Özet
Küçük Linux kartlarda (512 MB–2 GB RAM) birden çok bağımsız işi (protokol okuyucu,
süzgeç, buluta köprü, yerel kural) yönetmenin bugünkü yolu Docker'dır. Docker'ın
işlemci yükü ihmal edilebilir, ama belleği ve donanım erişimi sorundur. Edgeslot, işleri
ayrı süreçlerde native hızda çalıştıran, donanım erişimini manifestle sınırlayan ve
tek küçük ikiliden oluşan bir çalışma zamanıdır.

## 2. Tez ve dayanak
- Sorun hız değil: Raspberry Pi'de Docker'ın işlemci ek gecikmesi ~%0,5 ölçülmüş (arXiv 2505.02082).
- Sorun bellek: bir ölçümde Pi 3B+'ta Docker servisi 113 MB, konteyner başına ~15 MB.
- Sorun donanım: seri port, I2C, GPIO'yu konteynere güvenli ve dar kapsamlı vermek zahmetli.
- Öneri: yetki = dosya tanımlayıcısı; eklenti yalnızca kendisine verilen aygıtı görür.

## 3. Hedef kitle
1. Endüstriyel ağ geçidi yazanlar: Modbus/CAN/seri cihazlardan veri toplayıp buluta taşıyanlar.
2. Kendi ürünlerimiz: saha veri toplayıcısı ve durum izleme ağ geçidi ilk gerçek
   kullanıcı adaylarıdır.
3. Sahada onlarca-yüzlerce kart işleten firmalar (ödeme yapan taraf: filo yönetimi).

## 4. Rakipler ve fark
| Çözüm | Yaklaşım | Bıraktığı boşluk |
| --- | --- | --- |
| balena | IoT için Docker + filo yönetimi | Konteyner ağırlığı; donanım erişimi elle |
| Ocre / Atym | Wasm konteyner (<1 MB çalışma zamanı) + ticari panel | Native hız yok; donanıma yalnız sunulan arayüzle erişim |
| AWS Greengrass, Azure IoT Edge | Bulut sağlayıcı uç yığını | Buluta bağlı, ağır |
| Ubuntu Core (snap), Torizon | İşletim sistemi düzeyi paketleme | İşletim sistemine bağlı |
| systemd birimleri | Hafif, yerleşik | Veri yolu, yetki modeli, paketleme yok |
Fark: native hız + dosya tanımlayıcısıyla donanım yetkisi + kopyasız yerel veri yolu +
tek küçük ikili. Vazgeçilen: Wasm'ın gerçek sandbox'ı ve "bir kez derle her yerde çalıştır".
En yakın rakip Ocre/Atym (fonlu); onunla doğrudan yarış değil, "native ve donanıma yakın" nişi.

## 5. Mimari
```
edgeslotd (tek ikili)
 ├─ manifest okuyucu      slot.toml → doğrulama
 ├─ süreç yöneticisi      başlat · izle · yeniden başlat · cgroup v2 sınırları
 ├─ yetki aracısı         aygıtı açar → fd'yi eklentiye geçirir (SCM_RIGHTS)
 ├─ veri yolu             konu başına memfd halka tampon · yayınla-abone ol
 └─ denetim soketi        edgeslot CLI: list · logs · restart · install
eklenti (herhangi bir çalıştırılabilir) ◄─ Unix soketi + fd'ler
```
- **Manifest (`slot.toml`):** ad, sürüm, çalıştırılacak dosya, bellek/işlemci sınırı,
  `needs` (serial/i2c/gpio/net), yayınladığı ve abone olduğu konular.
- **Protokol:** uzunluk önekli küçük ikili mesajlar; sürüm alanı ilk günden var.
- **Kısıt:** Landlock + seccomp (çekirdek destekliyorsa), yoksa belgelenmiş daha zayıf kip.
- **Paket (`.slot`):** ikili + manifest + (ileride) imza; atomik kurulum ve geri alma.
- **SDK:** Rust (ilk), C başlığı, Python (ince sarmalayıcı).

## 6. Kapsam dışı (şimdilik)
Mikrodenetleyiciler (Zephyr/FreeRTOS) · Wasm çalıştırma · GPU/yapay zekâ hızlandırıcı ·
Kubernetes uyumu · Windows/macOS. (Filo paneli artık kapsamda, D-137.)

## 7. Gelir modeli
Apache-2.0 çalışma zamanı. Bu pazarda para çalışma zamanına değil filo yönetimine
ödenir (uzaktan güncelleme, izleme, geri alma). Sıra: (1) kendi ürünlerimizde kullanım,
(2) entegrasyon danışmanlığı, (3) ücretli yönetim paneli (Faz 4, kullanıcı kararıyla).

## 8. Yol haritası
| Faz | Ad | Kapı (ölçülebilir) |
| --- | --- | --- |
| 0 | Çekirdek kanıtı | x86'da 3 eklentili zincir; eklenti öldürülünce yalnız o yeniden başlar; izinsiz aygıt açılamaz; çalışma zamanı boşta ≤5 MB (x86) |
| 1 | Gerçek kart, gerçek protokol | Raspberry Pi'de aynı zincir; Modbus eklentisi simülatörden okur, MQTT'ye yayınlar; kartta bellek ve gecikme ölçülü; Docker tabanıyla karşılaştırma |
| 2 | Paket ve güncelleme | `.slot` paketi, atomik kurulum, başarısız güncellemede otomatik geri alma, imza doğrulama |
| 3 | Yayın | README + ölçüm tablosu + kurulum betiği; açık kaynak duyuru; kendi saha toplayıcımızda deneme |
| 4 | Depo ve içe aktarma | Depodan/OCI'den kurulum, 20 sanal cihazda aşamalı güncelleme (kötü sürüm durur), Docker imajından dönüştürülmüş eklenti çalışır, VM'de gerçek çekirdek sürücüleriyle aygıt yolu |
Faz 2–4 adım dosyaları, önceki fazın kapı adımında ölçüm sonuçlarına göre yazılır.

### Bölünme (D-063, D-064)
Faz 3 sonrası aynı model sunucu/masaüstü için ayrı ve bağımsız repoda (Hostslot) sürer; plan
docs/plans/hostslot.md. Edgeslot bağımsız devam eder (D-065): Faz 4 = sanal kart v2, paket deposu,
OCI, çekmeyle güncelleme, Docker içe aktarma (statik/musl imajlar, D-068). Filo paneli ertelendi.

### Faz 3 sonrası adaylar
- `.slot` paketlerini standart OCI depolarından çekme/gönderme (`edgeslot pull/push`).
- Tek statik ikili içeren Docker imajları için `edgeslot import`.
- podman ile çalışan bir konteyneri sıradan eklenti olarak başlatıp izleme (Docker'ın yerine değil, yanında).

### Ürün yönü (D-137, 2026-12-08)
| Faz | Ad | Kapı (ölçülebilir) |
| --- | --- | --- |
| 18 | Filo sunucusu, cihaz kaydı, panel | 20 sanal cihaz kaydolur ve nabız atar; çevrimdışı tespiti; sahte imza/iptal reddi; panel ekran görüntüleri |
| 19 | OTA ve uzaktan yapılandırma | Aşamalı dağıtım (kanarya → dalgalar); kötü sürüm kanaryada otomatik durur ve geri alınır; config 20 cihaza ulaşır ve geri alınır; denetim izi |
| 20 | Ürün cilası ve demo | Kullanıcılar/roller, uyarılar, cihazdan canlı günlük, ölçüm geçmişi, tek satır cihaz kurulumu (systemd Delegate dahil), `demo` kipi, yatırımcı demo betiği |

## 9. Riskler
- Fonlu rakip (Atym) aynı iş modelini kullanıyor → niş dar tutulur, ilk kullanıcı kendi ürünlerimiz.
- Gerçek sandbox olmadan "güvenli" iddiası zayıf → iddia "dar yetki + çökme izolasyonu" ile sınırlı tutulur.
- Kart yoksa Faz 1 kapısı geçilemez → Faz 0 boyunca bir Raspberry Pi (tercihen 4/5 ve bir Zero 2 W) temin edilir.
- cgroup/Landlock desteği karttan karta değişir → her özellik için "yoksa ne olur" belgelenir ve test edilir.
- Rust çapraz derleme ve qemu bulut oturumunda sorun çıkarabilir → Faz 0/01 bunu ilk iş doğrular.
