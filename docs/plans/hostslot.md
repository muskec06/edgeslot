# Hostslot — sunucu ve masaüstü çalışma zamanı (plan, 2026-12-04)

Edgeslot'un küçük kart için kurduğu modelin (eklenti = ayrı süreç, native hız, yetki = fd,
kopyasız paylaşımlı bellek, imzalı paket + geri alma) sunucu ve masaüstüne taşınması. Ayrı repo
`hostslot`; lisans ücretli katman kararıyla verilir (D-063). Edgeslot küçük kart ürünü olarak kalır.

> Not (D-065): Edgeslot Hostslot'tan bağımsızdır; aşağıdaki yol haritasındaki Edgeslot sütunu geçersiz, güncel plan docs/STATUS.md Faz 4.

## Ad
`hostslot`: "eklenti sunucusu" anlamı, Edgeslot ile aile adı. crates.io, PyPI, npm'de boş; web'de
aynı adlı yazılım ürünü yok; GitHub'da aynı adlı tek küçük repo var. Marka/alan adı araması kullanıcıda.

## Rakipler ve konum
| Rakip | Güçlü yanı | Hostslot'un farkı | Hostslot'un zayıflığı |
| --- | --- | --- | --- |
| systemd (servis yalıtımı) | Her Linux'ta var, ek yük yok | Eklentiler arası kopyasız veri yolu, fd ile aygıt/peer yetkisi, imzalı paket + otomatik geri alma | systemd'nin yaygınlığı; yalnızca Linux |
| Docker / Podman | İmaj ekosistemi, ağ, araçlar | Açılış ve bellek (ölçüldü: ilk kayıt 13 vs 740 ms, RSS 2,5 vs 190 MB, x86), tek ikili | Ekosistem yok; kök dosya sistemi kipi yok (D-060) |
| WASM (wasmtime, Wasmer, Extism) | Güçlü sandbox, taşınabilir, çok platform | Native hız, her dil/ikili, iş parçacığı/SIMD/GPU kısıtı yok | Yalıtım çekirdek paylaşımlı (seccomp/Landlock), WASM'den zayıf |
| Süreç dışı eklenti kitaplıkları (hashicorp go-plugin, gRPC/stdio) | Basit, olgun | Veri kopyalanmaz (memfd halka); çökme izolasyonu + yeniden başlatma hazır | Büyük ikili protokol değişikliği |
| Flatpak / uygulama sandbox'ı | Masaüstü uygulama yalıtımı | Uygulama değil eklenti düzeyi; uygulamaya gömülebilir | Masaüstü dağıtım kanalı yok |
| Firecracker / microVM | En güçlü yalıtım | ms düzeyi açılış, MB altı ek yük | Çok kiracılı güvenilmez kod için yetersiz yalıtım |

**Konum:** "Native hızda, kopyasız veri akışlı, çökme izole eklenti sunucusu." Hedef iş yükleri:
medya/ses/video ve veri hatları (çerçeve/tampon kopyası maliyetli), endüstriyel PC/SCADA, üçüncü
taraf native eklenti alan masaüstü uygulamaları (ses, CAD, IDE). Güvenilmez çok kiracılı kod hedef değil.

## Performans iddiaları (ölçülen / ölçülecek)
- Ölçüldü (Edgeslot, x86): veri yolu p50/p99 36/121 µs (küçük kayıt); Docker'a göre bellek ~75×, açılış ~58× az.
- Ölçülmedi, ilk iş: büyük kayıtta (64 KB–4 MB) kopyasız yol vs Unix soket / gRPC (go-plugin) / Extism /
  wasmtime: aktarım hızı, gecikme, CPU. Aynı iş için native vs WASM hesap süresi.
- Hedef (doğrulanmadan yazılmaz): büyük çerçevede kopyalı IPC'ye göre belirgin düşük CPU ve gecikme.

## Riskler
- Sunucuda bellek avantajı değersiz; fark kopyasız veri ve işletim kolaylığında kanıtlanmalı.
- macOS/Windows: sandbox, paylaşımlı bellek ve tanımlayıcı geçişi baştan yazılır (en büyük maliyet).
- Yalıtım iddiası "dar yetki + çökme izolasyonu" ile sınırlı tutulur (PROJECT §9).

## 12 aylık yol haritası
| Dönem | Edgeslot (küçük kart) | Hostslot |
| --- | --- | --- |
| 1–3. ay | Bakım; ortak çekirdek ayrı crate'ler (supervisor, veri yolu, paket); yayın yok (D-062) | Repo iskeleti; kıyas ölçümü (yukarıdaki liste); Linux sunucu: systemd entegrasyonu, çoklu eklenti, yük testi |
| 4–6. ay | Kart gelirse [KART] ölçümü | Linux masaüstü: gömülebilir eklenti sunucusu kitaplığı + örnek uygulama; C/Python/Rust SDK ortak |
| 7–9. ay | Filo yönetimi ertelendi (D-064) | macOS: sandbox + paylaşımlı bellek + tanımlayıcı geçişi |
| 10–12. ay | — | Windows; lisans ve ürün/gelir kararı (D-006 yeniden ele alınır) |

## Kapı (Hostslot Faz 0)
Linux x86_64'te: kıyas ölçümü results/'ta; büyük kayıtta kopyasız yolun Unix soketten ve gRPC'den
hızlı olduğu ölçülü (değilse yön değiştirilir); bir masaüstü örnek uygulamada eklenti çökünce uygulama ayakta.
