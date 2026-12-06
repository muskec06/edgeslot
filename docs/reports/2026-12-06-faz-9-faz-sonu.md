# Edgeslot ilerleme raporu — 2026-12-06 — Faz 9 faz sonu

## Özet
Faz 9 kapısı 6/6 geçti (results/2026-12-06-gate-faz9.json). Paketler imzalı bağ taşıyor, `[[mount]]`
kök olmayan çalışma zamanında da çalışıyor, `import --config` ile kalan imajların 6/7'si öneriyle düzeliyor
ve ilk yerel aarch64 sayıları (bulut VM, kart değil) alındı.

## Tamamlanan adımlar (bu rapor dönemi)
| Adım | Commit | Bir cümle |
| --- | --- | --- |
| 05-config-yardimi | 684ec29 | `--config`; `--try` bunu önerir; config yolları kendi yerinde bağlı (nginx 200) |
| 06-faz9-kapisi | (bu commit) | gate_faz9.py 6/6; Faz 10 taslağı |
(01–04: docs/reports/2026-12-06-faz-9-ara-1.md)

## Ölçümler (x86_64 kapsayıcı; ARM: bulut VM; kart: ölçülmedi)
| Metrik | Değer | Önceki | Hedef |
| --- | --- | --- | --- |
| Test sayısı / durum | 394 / yeşil (x86); aarch64 VM'de tümü yeşil | 384 | yeşil |
| `--try` önerisiyle çalışan | 6 / 7 | 4 / 7 | ≥6 |
| nginx --mounts: günlük plugin.log'da, sayfa | evet, 200 (kök ve nobody) | dosyaya, 404 | evet |
| Boşta bellek / açılış / p99 1 KB (aarch64 VM) | 2,5 MB / 4,7 ms / 12,9 µs | ölçülmedi | ≤5 MB (kartta) |
| 5 servis porta (aarch64 VM) | 11–42 ms; Docker 77–111 ms | — | — |
| postgres --mounts (x86) | 1,0 s, sorgu 42 | 1,0 s | çalışır |
| pull fark, yalnız config | %98,9 | %98,9 | depo ile aynı |

## Yeni kararlar
- D-102: Faz 8 kapısı: devam. D-103: imzalı `[[link]]`, boru eklenti kullanıcısına ait.
- D-104: kök olmayan `[[mount]]` alt sürecin kullanıcı ad alanında. D-105: `import --config`.

## Riskler ve açık konular
- Ubuntu 24.04'te AppArmor kök olmayan bağlamayı engelliyor (yerel aarch64'te ölçüldü) → belgelendi.
- Kök olmayan yolda eklenti ayrı uid'e geçmiyor → Faz 10/04 taslağı.
- edgex-core-data başka servise bağlı → Faz 10/02–03 (başlatma sırası, compose).
- Depo public (D-101); private olunca arm-native çalışmaz → kullanıcı kararı.
- Kart yok (D-049): sayılar x86 ya da bulut VM.

## Sıradaki (taslak Faz 10, docs/steps/faz-10/)
- Başlatma sırası (`after`), compose içe aktarma, kök olmayan ayrı kullanıcı (subuid), veri klasörleri `--mounts` ile, kapı.
- Kullanıcıdan beklenen: kapı kararı (devam / yön değiştir / dur); depo görünürlüğü.
