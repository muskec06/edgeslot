# Kalıcı kararlar

Her oturum okur. Tek satır: `D-NNN | tarih | adım | karar | gerekçe`.
Değişen karar silinmez, sonuna "→ D-MMM ile değişti" eklenir.

| No | Tarih | Adım | Karar | Gerekçe |
| --- | --- | --- | --- | --- |
| D-001 | 2026-12-03 | planlama | Niş: endüstriyel ağ geçitleri için donanım farkında native eklenti çalışma zamanı | Ocre/Atym (Wasm) ve balena (Docker) ile doğrudan yarışmamak |
| D-002 | 2026-12-03 | planlama | Çekirdek Rust, tek statik ikili (musl) | Küçük ayak izi iddiası; çapraz derleme kolaylığı |
| D-003 | 2026-12-03 | planlama | Eklenti = herhangi bir çalıştırılabilir; Unix soketi protokolü | Dil bağımsızlığı |
| D-004 | 2026-12-03 | planlama | Yetki modeli: aygıtı çalışma zamanı açar, fd geçirir | Dar ve denetlenebilir donanım erişimi |
| D-005 | 2026-12-03 | planlama | Wasm çalıştırma kapsam dışı | Fark native hız; Wasm alanı dolu |
| D-006 | 2026-12-03 | planlama | Lisans Apache-2.0; ücretli katman filo yönetimi (Faz 4) | Bu pazarda para yönetim paneline ödeniyor |
| D-007 | 2026-12-03 | planlama | Faz 0 yalnız x86 + sahte aygıt; gerçek kart Faz 1 | Bulut oturumunda kart yok |
| D-008 | 2026-12-03 | faz-0/01 | ARM çapraz bağlama: rustup'ın rust-lld'si (musl hedefleri), cargo-zigbuild/cross yok | Ek araç/Docker gerektirmiyor; bulutta ve CI'da doğrudan çalışıyor |
| D-009 | 2026-12-03 | faz-0/01 | check.sh aarch64+armv7 için qemu-user `--version` duman testi koşar; qemu yoksa atlar | ARM ikilisinin gerçekten çalıştığını kartsız doğrulamak |
| D-010 | 2026-12-03 | faz-0/02 | Manifest ayrıştırma: serde + toml (varsayılan özellikler kapalı) | std'de TOML yok; aarch64 ikili 339→571 KB, kabul edilebilir |
| D-011 | 2026-12-03 | faz-0/02 | Her konunun tek yayıncısı olur; ikinci yayıncı manifest hatası | Halka tampon tek yazarlı kalır, kilitsiz ve basit |
| D-012 | 2026-12-03 | faz-0/02 | Manifest yeri `<klasör>/*/slot.toml`; göreli `exec` manifest klasörüne göre çözülür | Eklenti = kendi klasörü; Faz 2 `.slot` paketiyle uyumlu |
| D-013 | 2026-12-03 | faz-0/03 | Sistem çağrıları rustix ile (güvenli sarmalayıcı); daemon sinyalleri signal-hook; `unsafe` ayrıca fork–exec arası `pre_exec`'te | libc+unsafe yerine güvenli API; pre_exec fd geçirme sınırının parçası |
| D-014 | 2026-12-03 | faz-0/03 | Eklenti = kendi süreç grubu (setsid); ana süreç çıkınca grup SIGKILL; çalışma zamanı subreaper + PDEATHSIG | Yetim süreç kalmaz; çöken eklentinin artığı temizlenir |
| D-015 | 2026-12-03 | faz-0/03 | Sınırlar: cgroup v2 (devredilmiş alt ağaç) yoksa RLIMIT_DATA (yalnız bellek, CPU sınırsız + uyarı); cgroup v1 desteklenmez | DATA paylaşımlı memfd eşlemelerini saymaz; v1 eski |
| D-016 | 2026-12-03 | faz-0/03 | Yeniden başlatma: yalnız hata çıkışında; üstel bekleme 100 ms→30 s; art arda 5 çöküşte dur; 10 s kararlı koşu sayacı sıfırlar | Basit ve öngörülebilir; manifestte ayarı sonra eklenebilir |
| D-017 | 2026-12-03 | faz-0/04 | Uyandırma eventfd değil paylaşımlı futex (bildirim sayacı + bekleyen sayısı; bekleyen yoksa yazar sistem çağrısı yapmaz) | eventfd sayacını tek okur tüketir; çok okura her okur için fd + yayıncıda kayıt gerekirdi |
| D-018 | 2026-12-03 | faz-0/04 | Konu = 2 memfd (mühürlü boy): halka (abonelere salt-okunur fd) + sinyal sayfası (herkes yazar); okur kayıt boyu/kapasiteyi başlıktan değil izin mesajından alır | Abone halkayı bozamaz; bozuk başlık okuru sınır dışına taşıyamaz |
| D-019 | 2026-12-03 | faz-0/04 | Denetim soketi SOCK_SEQPACKET + uzunluk önekli mesaj; fd numarası `EDGESLOT_CONTROL_FD` ile; CLOEXEC yalnız çocukta (pre_exec) kaldırılır | Mesaj sınırı korunur; paralel spawn'da fd sızmaz (testte yakalandı) |
| D-020 | 2026-12-03 | faz-0/04 | Abone en yeni kayıttan başlar; kopya: yazarda 1 (veya `send_with` ile yerinde 0), okurda 1 memcpy; aracı/çekirdek kopyası yok | Seqlock doğrulaması kopya gerektirir; paylaşımlı belleğe yarışan &[u8] vermek güvensiz |
| D-021 | 2026-12-03 | faz-0/05 | Aygıt fd'leri el sıkışmada `Device` mesajlarıyla gelir; eklenti yolu değil fd'yi alır; aygıt açılamazsa yalnız o eklenti başlamaz | Yetki = fd; diğer eklentiler etkilenmez |
| D-022 | 2026-12-03 | faz-0/05 | I2C yetkisi veri yolu düzeyinde (i2c-dev adres kısıtlayamaz); adres SDK'da ve sahte aygıtta denetlenir, çekirdekte değil | Adres düzeyi zorlamak vekil (I2C_RDWR aracılığı) ister → Faz 1/04'te yeniden değerlendir |
| D-023 | 2026-12-03 | faz-0/05 | /dev gizleme: eklenti başına mount ad alanı + tmpfs /dev (null, zero, full, random, urandom, shm, fd bağları); root değilse uyarı + zayıf kip | Landlock tam izin listesi ister; ad alanı basit ve kernel 5.2+ her kartta var |
| D-024 | 2026-12-03 | faz-0/05 | Root çalışma zamanında eklentiler varsayılan `nobody` (65534) olarak koşar; çalışma dizini ona chown edilir | Root eklenti /dev'i yeniden bağlayabilir, /proc üzerinden runtime fd'lerini alabilirdi |
| D-025 | 2026-12-03 | faz-0/05 | GPIO: gpio-cdev v2 satır isteği fd'si (yalnız bildirilen hatlar); manifestte `direction = input|output`; sahte arka uç I2C/GPIO için SEQPACKET bellek içi | Satır fd'si çekirdek düzeyinde dar yetki; gerçek GPIO/I2C kartta (Faz 1) doğrulanacak |
| D-026 | 2026-12-03 | faz-0/06 | check.sh `edgeslot-bench --quick` eşikleri: boşta daemon RSS ≤5 MB, p99 ≤20 ms, 10 eklentiyle açılış ≤2 sn (x86) | Regresyonu yakalamak; bulut gürültüsüne karşı geniş |
| D-027 | 2026-12-03 | faz-0/06 | Sürüm profili: opt-level=s, LTO, codegen-units=1, panic=abort, strip (aarch64 700 KB; cargo varsayılanı 5.7 MB) | Ölçüldü (README tablosu); strip ve LTO en büyük etki |
| D-028 | 2026-12-03 | faz-0/07 | Faz 0 kapısı geçti (x86); kullanıcı kararı: devam, Faz 1 başlar | gate_faz0 6/6; rapor 2026-12-03-faz-0-faz-sonu |
| D-029 | 2026-12-03 | faz-0/07 | Faz 1 hedef kartı: BeagleBone (armv7, kullanıcıda olan tek kart); armv7 musl birincil ARM hedefi | Kullanıcı kararı; Pi ölçümü yok |
| D-030 | 2026-12-03 | faz-0/07 | İlk gerçek protokol: Modbus RTU/TCP (yalnız okuma) | Kullanıcı kararı; kendi saha toplayıcımız ilk kullanıcı |
| D-031 | 2026-12-03 | faz-1/01 | Faz 1/01 bölündü: 01a armv7 qemu-user emülatör koşusu (şimdi), 01b [KART] BeagleBone (kart gelene dek ertelendi); 02–05 kartsız ilerler | Kullanıcıda kart şu an yok; emülatör işlev doğrular, ölçüm vermez |
| D-032 | 2026-12-03 | faz-1/02 | modbus-reader yapılandırması manifest `args` ile (`--rtu/--tcp`, `--point ad:tablo:adres:tip[:ölçek]`); nokta başına bir okuma (toplu okuma yok); değer kaydı 24 B (unix_ms, nokta, durum, istisna kodu, f64; hata=NaN), `<konu>/stats` 32 B toplam sayaçlar | Manifest şeması çekirdekte kalır; basit ve tahmin edilebilir; toplu okuma gerekirse sonra eklenir |
| D-033 | 2026-12-03 | faz-1/02 | Modbus yalnız FC3/FC4 (okuma); istisnada yeniden deneme yok, zaman aşımı/CRC'de `--retries` kadar; TCP'de geç gelen yanıt işlem no ile atlanır | Sahaya yazma kullanıcı onayı ister; aynı istisna tekrar gelir |
| D-034 | 2026-12-03 | faz-1/03 | Ağ yetkisi de fd: manifest `needs.connect = ["host:port"]`; çalışma zamanı bağlanır, soketi `Connected` ile geçirir (protokol v3). `net` alanı 04'teki ad alanı için kalır | "Yetki = fd" ilkesi; eklenti ağsız ad alanında da aracıya ulaşır; adres başına izin |
| D-035 | 2026-12-03 | faz-1/03 | MQTT: kendi asgari 3.1.1 istemcimiz (QoS 1, en az bir kez, DUP ile yeniden gönderim); TLS bu adımda yok (yanına TLS sonlandıran vekil) | Bağımlılıksız, küçük ikili; rustls/ring ARM'a C çapraz derleyici ister — TLS Faz 2'de yeniden ele alınır |
| D-036 | 2026-12-03 | faz-1/03 | Köprü tamponu: bellek kuyruğu (vars. 1000) taşınca en eskiler disk biriktirmesine (segment dosyaları, vars. 16 MB); dolunca en eski segment atılır ve sayılır; segment tüm kayıtları onaylanınca silinir | Bağlıyken diske yazmaz (flash aşınması); sıra korunur; yeniden başlatmada onaysızlar tekrar gider |
| D-037 | 2026-12-03 | faz-1/03 | Rust sürümü sabit: rust-toolchain.toml `1.100.1`; yükseltme ayrı commit ile | CI `stable` yeni clippy kuralıyla main'i kırdı (yerel 1.97); yerel = CI |
| D-038 | 2026-12-03 | faz-1/04 | Kısıt katmanı bağımlılıksız (yalnız `libc`): Landlock kuralları ve seccomp BPF çalışma zamanında hazırlanır, çocuk exec öncesi yalnız 3 çağrı yapar (no_new_privs, restrict_self, seccomp). seccomp = yasak listesi (EPERM), gerisi serbest | landlock/seccompiler crate'leri fork sonrası bellek ayırabilir; yasak listesi bilinmeyen eklentileri (Python vb.) kırmaz |
| D-039 | 2026-12-03 | faz-1/04 | Dosya varsayılanı: sistem dizinleri (/usr /lib /bin /etc /opt /proc …) oku+çalıştır, eklenti klasörü ve ikilisi oku, iş dizini tam (TMPDIR=iş dizini), /dev yalnız listele + null/zero/urandom/shm; ek yollar `needs.read`/`needs.write` | En az yetki; dinamik bağlı ve yorumlanan eklentiler çalışır |
| D-040 | 2026-12-03 | faz-1/04 | Ağ: `net="none"` (vars.) IPv4/IPv6/paket soketi yok + Landlock TCP (ABI 4+) + root iken boş ağ ad alanı; `"local"` şimdilik `"open"` ile aynı; dış bağlantı `needs.connect` ile | Döngüsel adres kısıtı çekirdekte bugün uygulanamıyor; fd yetkisi zaten yeterli |
| D-041 | 2026-12-03 | faz-1/04 | Özellik yoksa: uyarı ve zayıf kip; manifestte `strict = true` ise eklenti başlatılmaz. `edgeslotd features` çekirdek yeteneklerini JSON yazar (kart: `board_run.sh sandbox`) | BeagleBone 5.10 çekirdeğinde Landlock yok; kullanıcı seçer |
| D-042 | 2026-12-03 | faz-1/05 | C SDK tek başlık (`sdk/c/edgeslot.h`, STB tarzı, `__atomic` + futex, init sonrası bellek ayırmaz); Python SDK tek dosya (`sdk/python/edgeslot.py`, socket/mmap/struct + futex için ctypes), eklentinin yanına kopyalanır | Paket yöneticisi yok; Landlock eklenti klasörü dışını okutmaz |
| D-043 | 2026-12-03 | faz-1/05 | Python'da paylaşımlı bellekte atomik artırma yok: bekleyen sayacı atomik değil, bekleme 50 ms üst sınırlı | Kayıp güncelleme yalnız gecikme/fazla uyanma doğurur, veri kaybı değil |
| D-044 | 2026-12-03 | faz-1/06 | Docker karşılaştırması: aynı statik `chain-stage` ikilisi; Edgeslot veri yolu vs alpine konteynerleri + Unix datagram soketi (`--network none`, en ucuz konteyner arası IPC); bellek = çalışması gereken her şey (dockerd+containerd+shim+konteyner) | Docker'a en iyi durumu vermek; sonuç abartılmasın |
