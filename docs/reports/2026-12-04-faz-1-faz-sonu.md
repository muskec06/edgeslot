# Edgeslot ilerleme raporu — 2026-12-04 — faz-1 faz sonu

En fazla 40 satır. Ham veri: results/2026-12-04-gate-faz1.json, `python3 scripts/progress.py`.
## Özet
Faz 1 kapısı sanal donanımda geçti (D-049). Modbus → MQTT zinciri gerçek edgeslotd altında dört mimaride uçtan uca çalışıyor. ARM'da gerçek Debian 5.10 çekirdekli VM, 128 MB RAM'de bile yeşil. Gerçek kart ölçümü yok; kart satırları "ölçülmedi".

## Tamamlanan adımlar (bu rapor dönemi)
| Adım | Commit | Bir cümle |
| --- | --- | --- |
| 07-faz1-kapisi | (bu push) | `gate-faz1`: 6 denetim × 5 koşu (x86_64, i686, armv7 512/128 MB, aarch64), hepsi geçti |

## Kapı sonuçları (gate-faz1)
| Koşu | Daemon RSS | Eklenti RSS (okuyucu/köprü) | Gecikme p50/p99 | İlk kayıt |
| --- | --- | --- | --- | --- |
| x86_64 (statik musl, bulut) | 948 KB | 352 / 580 KB | 1 / 2 ms | 124 ms |
| i686 (bulut) | 924 KB | 380 / 588 KB | 1 / 1 ms | 186 ms |
| armv7 VM 512 MB | 728 KB | ? / 456 KB | 5 / 8 ms* | 292 ms* |
| armv7 VM 128 MB | 728 KB | ? / 456 KB | 5 / 9 ms* | 230 ms* |
| aarch64 VM 512 MB | 808 KB | ? / 448 KB | 4 / 10 ms* | 209 ms* |
| BeagleBone (kart) | ölçülmedi | ölçülmedi | ölçülmedi | ölçülmedi |
\* emülasyon zamanlaması, kart sayısı değil. "?": VM'de okuyucu RSS'i 4 KB okundu, ölçüm hatası şüphesi.

Denetimler: doğru değerler ve sıra; 3 sn broker kesintisinde kayıp yok (en büyük boşluk 1 yoklama);
cihaz arızası raporlanıp ~100 ms'de toparlanıyor; okuyucu öldürülünce yalnız o yeniden başlıyor;
daemon ≤5 MB; kapanışta eklenti kalmıyor. Docker (x86): 2.3 vs 200 MB RSS (06).
PROJECT §8 hedefleri: zincir, Modbus→MQTT, bellek/gecikme, Docker — sanalda evet, kartta ölçülmedi.

## Yeni kararlar
- D-049: kart uzun süre yok; tüm testler ve kapılar sanal, kart koşuları gelince ek kanıt

## Riskler ve açık konular
- Kart zamanlaması bilinmiyor (VM emülasyon) → kart gelince `board_run.sh faz0|sandbox|soak|docker-karsilastirma`
- BeagleBone 5.10 çekirdeğinde Landlock yok → seccomp + ad alanları + fd yetkisi kalır
- VM'de okuyucu RSS'i 4 KB okundu → Faz 2/01 başında incelenecek
- sdks testi qemu-user'da bir kez takıldı (yeniden üretilemedi) → izleniyor

## Sıradaki (Faz 2: paket ve güncelleme, taslak)
- 01 çok mimarili `.slot` paketi · 02 imza · 03 atomik kurulum · 04 otomatik geri alma
- 05 çalışma zamanı güncellemesi · 06 Faz 2 kapısı (sanal)
- Kullanıcıdan beklenen: devam / yön değiştir / dur kararı
