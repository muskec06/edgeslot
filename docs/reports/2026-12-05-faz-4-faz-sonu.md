# Edgeslot ilerleme raporu — 2026-12-05 — faz-4 faz sonu

## Özet
Faz 4 kapısı sanal donanımda (D-049) 5 koşunun hepsinde geçti: Docker imajı (nats) içe aktarılıp OCI
deposundan ve HTTP deposundan (ajan) kurulup çalıştı; 20 x86 + 1 armv7 VM cihazında aşamalı güncelleme,
kötü sürüm canary'de durdu; aarch64 VM cihazıyla aynı senaryo; armv7/aarch64 VM'lerinde gerçek çekirdek
sürücüleriyle aygıt yolu. Kart: ölçülmedi.

## Tamamlanan adımlar (bu rapor dönemi)
| Adım | Commit | Bir cümle |
| --- | --- | --- |
| faz-4/07-docker-import | d9603ab | Statik/musl imaj → imzalı paket; `[env]`, `${SLOT_DIR}`/`${ARCH}` |
| faz-4/08-faz4-kapisi | 1b7d07e | `gate_faz4`: zincir 7/7, filo 10/10 (armv7 ve aarch64 VM), aygıt yolu 2 VM |

## Ölçümler (kapı: results/2026-12-05-gate-faz4.json)
| Metrik | Değer | Önceki | Hedef |
| --- | --- | --- | --- |
| Kapı | 5/5 koşu geçti (zincir, filo+armv7 VM, filo+aarch64 VM, aygıt armv7/aarch64) | Faz 3: 5/5 | yeşil |
| Test sayısı | 156 / yeşil (workspace, x86) | 147 | yeşil |
| Daemon RSS boşta (eklentisiz) | x86 2,9 MB; armv7 VM 964 KB; aarch64 VM 936 KB | — | ≤5 MB (kart: ölçülmedi) |
| Ajan RSS | x86 3,8 MB; armv7 VM 988 KB; aarch64 VM 1004 KB | — | — |
| İyi sürüm: canary / terfiden sonra yayılma | 5,7 s / 3,6 s (20 cihaz, 1 s yoklama, x86) | 6,0 / 3,5 s | — |
| Kötü sürüm geri alındı (canary) | 3,1 s, terfi reddedildi | 2,9 s | durur |
| İçe aktar → OCI → kur → port açık | 8,0 s (nats, 16,2 MB paket, x86) | — | — |
| İkili boyutu (aarch64 edgeslotd) | 927760 bayt | 907896 | — |

## Yeni kararlar
- Bu dönemde yok (D-074–D-076 ara-2 raporunda).

## Riskler ve açık konular
- glibc (2/26) ve yorumlanan (6/26) imajlar dönüşmüyor → Faz 5 taslağı 02/03
- Ajan x86'da edgeslotd'den büyük → Faz 5 taslağı 04
- install.sh servisleri gerçek systemd/OpenRC'de denenmedi → Faz 5 taslağı 05
- Ücretli filo yönetimi (panel) hâlâ ertelendi → ürün kararı kullanıcıda
- Tüm sayılar x86 kapsayıcı veya emülasyonlu VM; kart: ölçülmedi

## Sıradaki
- Faz 5 taslağı (docs/steps/faz-5/): glibc import, podman eklentisi, ajan belleği, gerçek init, kapı
- Kullanıcıdan beklenen: devam / yön değiştir / dur
