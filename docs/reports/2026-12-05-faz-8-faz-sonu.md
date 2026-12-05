# Edgeslot ilerleme raporu — 2026-12-05 — Faz 8 faz sonu

## Özet
Faz 8 kapısı 8/8 geçti (results/2026-12-05-gate-faz8.json). İmaj yolları eklentinin görünümüne bağlanıyor, `import --try` öneri veriyor, `pull` fark/devam yapıyor, ARM öykünmede ve yerel aarch64 koşucusunda doğrulandı. Lisans tescilliye çevrildi (D-101); depo ARM CI için geçici public.

## Tamamlanan adımlar (Faz 8)
| Adım | Commit | Bir cümle |
| --- | --- | --- |
| 01-kapsam | 2441835 | Kapı kararı devam (D-097) |
| 02-imaj-gorunumu | 41218c1 | `[[mount]]`, import `--mounts`; nginx değişikliksiz |
| 03-import-deneme | 7a9fd5c | `import --try` → `suggest:`; uygulanmaz |
| 04-pull-fark | 28e1676 | `pull` depo indirmesinin fark/devam yolunda |
| 05-arm-oykunme | 2b2d51f, 25d70f5 | qemu-user armv7/aarch64; yerel arm64 iş akışı; lisans |
| 06-faz8-kapisi | (bu commit) | gate_faz8.py 8/8 |

## Ölçümler (x86_64 kapsayıcı; ARM: öykünme ve bulut VM; kart: ölçülmedi)
| Metrik | Değer | Önceki | Hedef |
| --- | --- | --- | --- |
| Test sayısı / durum | 384 / yeşil (x86); aarch64 VM'de tümü yeşil | 372 | yeşil |
| Değişikliksiz çalışan imaj (x86, --mounts) | 13 / 20 | 11 / 20 | ≥12 |
| `--try` önerisiyle çalışan | 4 / 7 (7'sine öneri) | — | ≥4 |
| postgres soket ayarsız (--mounts) | 1,0 s, sorgu 42 | ayarlı 1,2 s | çalışır |
| pull fark, yalnız config değişikliği | %98,9 (depo ile ±1,2 KB) | bütün dosya | depo ile aynı |
| armv7 öykünme (nats, mosquitto, redis, nginx; postgres) | 4/4; postgres 5,2 s | ölçülmedi | 4 imaj |
| aarch64 yerel VM (Landlock ABI 8, seccomp) | 4/4 imaj; postgres 1,0 s | — | — |
| Ajan belleği musl / glibc (VmHWM) | 1,36 / 3,24 MB | 1,29 / 3,11 MB | — |

## Yeni kararlar
- D-098: `[[mount]]`; Landlock kuralları bağlamadan sonra çocukta.
- D-099: `import --try`; öneriler kendiliğinden uygulanmaz.
- D-100: ARM doğrulaması qemu-user + elle tetiklenen yerel arm64 iş akışı.
- D-101: lisans tescilli, tüm hakları saklı; `publish = false`.

## Riskler ve açık konular
- Apache-2.0 metni depo public olduktan sonra birkaç dakika açıktı; eski commit'lerde görünür → hukuki değerlendirme kullanıcıda; depo private yapılmalı.
- Sandbox ARM'da yalnız bulut VM'de sınandı (qemu-user sınamaz); `[[mount]]` kök ister; nginx günlükleri dosyaya.
- Depo private olunca ücretsiz arm64 koşucusu kalmaz.

## Sıradaki (taslak Faz 9, docs/steps/faz-9/)
- Paket bağları, kök olmayan görünüm, yerel ARM ölçümü, config yardımı, kapı. Kullanıcıdan beklenen: kapı kararı (devam / yön değiştir / dur); depoyu private yapmak.
