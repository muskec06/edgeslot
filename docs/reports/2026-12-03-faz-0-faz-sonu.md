# Edgeslot ilerleme raporu — 2026-12-03 — Faz 0 faz sonu

## Özet
Faz 0 kapısı x86'da yeşil: üç eklentili zincir gerçek daemon altında doğru veri taşıyor, öldürülen
eklenti tek başına geri geliyor, bildirilmemiş aygıt görünmüyor, boşta daemon 2.9 MB. Ara rapordan
beri yetki modeli (fd + özel /dev + nobody), ayak izi ölçümü ve kapı eklendi; CI iki gerçek hata yakaladı.

## Tamamlanan adımlar (bu rapor dönemi)
| Adım | Commit | Bir cümle |
| --- | --- | --- |
| 05-yetki-fd | df4c239 | Aygıt fd ile gelir; eklenti başına özel /dev; root iken nobody; sahte pty/I2C/GPIO |
| 06-ayak-izi | d3c4393 | Gerçek daemonla RSS/PSS, açılış, CPU; check'te eşik; boyut matrisi |
| 07-faz0-kapisi | a87c120 | examples/chain + gate_faz0.py: 6/6 denetim geçti (x86, root) |

## Ölçümler
| Metrik | Değer | Önceki | Hedef |
| --- | --- | --- | --- |
| Test sayısı / durum | 55 / yeşil (CI yeşil) | 46 | yeşil |
| Çalışma zamanı boşta bellek (hangi makine) | 2.6 MB (1 eklenti), 2.9 MB (zincir, 4 eklenti) — x86 bulut | ölçülmedi | ≤5 MB |
| Eklenti başına ek bellek | daemon +32 KB; boşta Rust eklenti ~2.0 MB RSS / 0.2 MB PSS | ölçülmedi | |
| Mesaj gecikmesi p99 (1 KB) | 143 µs (p50 38 µs), x86 bulut | 178 µs | |
| İkili boyutu (aarch64) | 700 KB (cargo varsayılanı 5.7 MB) | 685 KB | |
| Kartta herhangi bir ölçüm | ölçülmedi | — | Faz 1 |

## Yeni kararlar
- D-021…D-025: aygıt fd'si el sıkışmada, I2C veri yolu düzeyi yetki, mount ad alanıyla özel /dev, nobody, gpio-cdev v2.
- D-026, D-027: bench eşikleri check'te; boyut odaklı sürüm profili.

## Riskler ve açık konular
- Gerçek I2C/GPIO arka uçları ve cgroup v2 hiç donanımda denenmedi → Faz 1/01 kart kurulumu.
- I2C adres kısıtı çekirdekte zorlanmıyor (D-022) → Faz 1/04 kısıt katmanında vekil kararı.
- nobody'nin eklenti ikilisine erişimi kurulum yoluna bağlı (CI'da yakalandı) → Faz 2 paket düzeni.
- Daemon SIGKILL'de eklenti torunları kalabilir → cgroup.kill (Faz 1/04).

## Sıradaki
- Faz 1: kart kurulumu, Modbus eklentisi, MQTT köprüsü, kısıt katmanı, C/Python SDK, Docker karşılaştırması, kapı.
- Kullanıcıdan beklenen: kapı kararı (devam / yön değiştir / dur), eldeki kart(lar), ilk gerçek protokol.
