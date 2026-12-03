# Edgeslot — Claude Code kuralları

Edgeslot, Raspberry Pi / BeagleBone sınıfı Linux kartlar ve endüstriyel ağ geçitleri
için hafif bir eklenti çalışma zamanıdır. Her eklenti ayrı süreçte, native hızda
çalışır; donanıma (seri port, I2C, GPIO) yalnızca manifestte bildirdiği kadar
erişir; eklentiler paylaşımlı bellek üzerinden kopyasız konuşur. Docker'ın yerine
değil, Docker'ın ağır kaldığı küçük kartlar için. Hedef: açık kaynak çalışma
zamanı + ücretli filo yönetimi. Ayrıntı: docs/PROJECT.md (baştan sona okunmaz).

## Donanım kuralı (en önemli kural)
- Bulut oturumunda kart YOK. Her donanım erişimi bir arayüzün arkasındadır ve
  sahte arka ucu vardır (seri için pty, I2C/GPIO için bellek içi sahte aygıt);
  testler x86-64 Linux'ta sahte arka uçla koşar.
- ARM doğrulaması: çapraz derleme (aarch64, armv7) her check'te; mümkünse
  qemu-user ile ARM ikilisinin duman testi.
- Adım başlığında [KART] varsa: kurulum betiğini ve tek komutu hazırla, push et,
  DUR ve kullanıcıdan gerçek kartta çalıştırmasını iste. Sonuç
  `results/<tarih>-<ad>.json` olarak repoya girer.
- Kart ölçümü (bellek, gecikme, açılış süresi) uydurulmaz; x86 sayısı kart
  sayısı diye yazılmaz. Sonuç yoksa "ölçülmedi" yazılır.
- Gerçek sahadaki cihaza (inverter, PLC, sayaç) yazma yalnızca kullanıcının o
  oturumdaki açık onayıyla yapılır.

## Temel kurallar
- Eklenti = herhangi bir çalıştırılabilir dosya. Çalışma zamanıyla Unix soketi
  üzerinden konuşur; dil bağımsızdır (SDK'lar yalnızca kolaylıktır).
- Yetki = dosya tanımlayıcısı. Aygıtı çalışma zamanı açar ve tanımlayıcıyı
  eklentiye geçirir; eklentinin kendisi /dev altını göremez. Manifestte olmayan
  kaynak açılmaz.
- Eklentiler arasında veri kopyalanmaz: memfd tabanlı paylaşımlı halka tampon,
  tanımlayıcı SCM_RIGHTS ile geçirilir.
- Çalışma zamanı tek statik ikilidir, arka plan servisi dışında bağımlılığı
  yoktur; boşta bellek hedefi ≤5 MB (kartta ölçülür).
- Bir eklenti çökerse yalnızca o yeniden başlar; bunun testi vardır.
- Belirli bir ürüne bağımlılık çekirdeğe girmez; protokol
  eklentileri ayrı crate'tir.
- Dil: Rust (stable), cargo workspace; `cargo fmt`, `clippy -D warnings`, `cargo test`.
  `unsafe` yalnızca fd/mmap sınırında, gerekçe yorumuyla.

## Komutlar
- Kurulum: `bash scripts/setup.sh` · Kontrol: `bash scripts/check.sh`
- Ölçüm (x86, hızlı): `cargo run -p edgeslot-bench --release -- --quick`
- Ölçüm (kart, kullanıcı): `bash scripts/board_run.sh <ad>`
- İlerleme özeti: `python3 scripts/progress.py`

## Oturum düzeni

### Okuma sırası (yalnızca bunlar)
1. docs/STATUS.md — sıradaki adım ve son devir notları
2. docs/DECISIONS.md — kalıcı kararlar
3. docs/steps/<faz>/<NN>-*.md — adımın tanımı ("Oku" satırındaki dosyalar dahil)
4. Devir notunda adı geçen ve dokunacağın kod dosyaları
docs/PROJECT.md'yi baştan sona okuma; gerekirse grep ile ilgili bölümü oku. Tüm repoyu tarama.

### Tek adım
- Her oturum TEK adım yapar. Adım dosyasındaki "Kapsam dışı"na dokunma.
- Adım bir oturuma sığmayacak kadar büyükse adım dosyasını NNa/NNb diye böl,
  STATUS'a ekle, yalnızca NNa'yı yap.
- Belirsizlikte en makul seçimi yap, devir notuna yaz, devam et. Kalıcı etkisi
  olan seçimi DECISIONS.md'ye ekle.
- Ürün, maliyet, lisans veya dış hizmet (hesap, ücretli API) kararı gereken yerde dur ve sor.

### Token disiplini
- Dosyaları hedefli oku (grep/rg, satır aralığı); aynı dosyayı tekrar okuma.
- Kontrol için yalnızca `bash scripts/check.sh` çalıştır: tam log /tmp'ye yazılır,
  ekrana yalnızca özet ve hatalar gelir. Uzun çıktı üreten her komutu dosyaya
  yönlendir, `tail`/`grep` ile bak (runbrief kuruluysa onunla çalıştır).
- Büyük dosyaları (lock dosyaları, ölçüm dökümleri, build çıktısı, ikili dosya)
  okuma; sayım/özet çıkaran kısa komut kullan.
- Yeni bağımlılık eklemeden önce standart kütüphaneyle çözülüp çözülmediğine bak.
- Kullanıcıya son mesaj en fazla 10 satır: ne yapıldı, test durumu, commit hash'i,
  sıradaki adım. Kod veya dosya içeriği tekrar etme.

### main her zaman yeşil
- main'e yalnızca `bash scripts/check.sh` temizken push edilir. PR açılmaz.
- Adım bitince: check → commit → `git push origin main` → STATUS güncelle (aynı push).

### Yarım kalan adım
Bağlam dolmak üzereyse veya çözülemeyen bir sorun varsa durmadan önce:
- Testler yeşilse: commit + push main; adımı STATUS'ta "yarım" yap.
- Testler kırmızıysa: `wip/<adım-adı>` dalına commit + push; main'de yalnızca
  STATUS güncellenir ("yarım, kod wip/<adım-adı>'nda").
- Her iki durumda devir notuna "Kalan" listesini yaz.

### Devir notu (her adım sonunda, STATUS.md'ye, en fazla 8 satır)
```
### <adım-adı> — tamam|yarım (<commit-hash>)
- Ne var: <dosya/modül> (<önemli fonksiyon/sınıf>), ...
- Sonraki adımın kullanacağı: <arayüz/imza>
- Çalıştır: <tek komut>
- Ölçüm: <varsa sayı + hangi makine>
- Karar: <varsa; kalıcıysa DECISIONS.md'ye de>
- Açık/sorun: <varsa>
- Kalan: <yalnızca yarım adımda>
```

### STATUS.md bakımı (büyümeyi sınırla)
- STATUS.md'de yalnızca mevcut fazın tablosu, SON 3 devir notu ve "Denenip
  alınmayanlar" (en fazla 5 satır: işe yaramayan yaklaşım + neden) durur.
- Eski devir notları docs/history/<faz>.md'ye taşınır; faz bitince tablosu da.

### DECISIONS.md
- Her karar tek satır: `D-NNN | tarih | adım | karar | gerekçe (kısa)`.
- Karar değişirse eski satır silinmez; "→ D-MMM ile değişti" eklenir.
- 60 satırı geçerse değişmiş kararları docs/history/decisions-archive.md'ye taşı.

### Faz kapısı
- Her fazın son adımı kapıdır: `scripts/gate_fazN.py` fazın ölçülebilir hedefini
  uçtan uca sınar. Kapı geçmeden sonraki faza başlanmaz.
- Kapı adımı ayrıca sonraki fazın adım dosyalarını gözden geçirir (ölçüm
  sonuçlarına göre günceller) ve STATUS tablosunu kurar.
- Kapıda "devam / yön değiştir / dur" kararı kullanıcıya sorulur.

### Raporlama
- Her faz sonunda (zorunlu), her 4 tamamlanan adımda bir veya kullanıcı "rapor" isterse.
- docs/reports/YYYY-MM-DD-<faz>-<ara|faz-sonu>.md, en fazla 40 satır, Türkçe,
  docs/reports/TEMPLATE.md biçiminde. Ham veri: `python3 scripts/progress.py`.
- Rapor ayrı oturum değildir; tetiklendiği adımın sonunda aynı push'a girer.

### Dil
- Kullanıcıyla Türkçe ve kısa. Kod, kod yorumları, commit mesajları ve README
  İngilizce (proje açık kaynak yayımlanacak). STATUS, devir notları, kararlar,
  adım dosyaları ve raporlar Türkçe.

## Mevcut faz
Faz 1 — Gerçek kart, gerçek protokol. Kart: BeagleBone (armv7). Amaç: Faz 0 zincirini kartta
koşturmak, Modbus okuyucu + MQTT köprüsü, kısıt katmanı, C/Python SDK, Docker karşılaştırması.
