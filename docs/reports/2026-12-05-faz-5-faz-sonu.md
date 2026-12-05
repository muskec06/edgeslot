# Edgeslot ilerleme raporu — 2026-12-05 — faz-5 faz sonu

## Özet
Faz 5 kapısı 6/6 koşuda geçti: glibc imajları (fluent-bit, promtail) paket olarak çalışıyor, yorumlanan
imaj (node-red) podman'da container-run ile gözetimli, ajan bütçede, install.sh servisleri gerçek
systemd ve OpenRC altında doğrulandı, Faz 4 zinciri bozulmadı. Kart: ölçülmedi.

## Tamamlanan adımlar (bu rapor dönemi)
| Adım | Commit | Bir cümle |
| --- | --- | --- |
| faz-5/05-init-dogrulama | 51f2180 | `vm_init.py`: Debian/systemd ve Alpine/OpenRC VM'lerinde 8/8 |
| faz-5/06-faz5-kapisi | e8d394a | `gate_faz5`: glibc, podman, ajan, systemd, OpenRC, Faz 4 regresyonu |

## Ölçümler (kapı: results/2026-12-05-gate-faz5.json)
| Metrik | Değer | Önceki | Hedef |
| --- | --- | --- | --- |
| Kapı | 6/6 koşu geçti | Faz 4: 5/5 | yeşil |
| Test sayısı | 165 / yeşil (workspace, x86) | 156 | yeşil |
| Daemon boşta | x86 musl 1,04 MB; systemd VM 1044 KB, OpenRC VM 1032 KB | 1,05 MB | ≤5 MB (kart: ölçülmedi) |
| Ajan tepe (64 MB üyeli paket, x86 musl) | 1,13 MB | 66,6 MB | ≤ 2× edgeslotd |
| glibc başlama (fluent-bit / promtail) | 23 / 53 ms (Docker 321 / 475 ms) | — | — |
| podman eklentisi: başlama / çöküşten dönüş | 1,1 s / 1,6 s | — | yalnız o |
| Gerçek init: kurulum / güncelleme / yeniden başlatma | systemd 11,0 / 2,3 / 8,5 s; OpenRC 4,1 / 2,1 / 3,4 s (emülasyon) | — | — |

## Yeni kararlar
- D-083: gerçek init denetimi x86_64 VM'lerinde (Debian systemd, Alpine OpenRC)

## Riskler ve açık konular
- Paketler büyük (16–110 MB): her güncelleme bütün paket → Faz 6 taslağı 02 (fark güncellemesi)
- Sahadan durum verisi yok (yeniden başlatma, bellek) → taslak 04
- Motor soketi erişimi = motor erişimi (container-run) → belgelendi
- Ücretli filo yönetimi ve yayın (D-062) kullanıcı kararı bekliyor
- Tüm sayılar x86 kapsayıcı veya emülasyonlu VM; kart: ölçülmedi

## Sıradaki
- Faz 6 taslağı (docs/steps/faz-6/): fark güncellemesi, OCI kaynaklı ajan, durum raporu, import eksikleri, kapı
- Kullanıcıdan beklenen: devam / yön değiştir / dur
