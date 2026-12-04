# Edgeslot ilerleme raporu — 2026-12-04 — faz-2 faz sonu

## Özet
Faz 2 kapısı sanal donanımda (D-049) 5 koşunun hepsinde geçti: 4 mimarili imzalı paket, imzasız/bozuk
paket reddi, rastgele öldürülen kurulumda tutarlılık, kötü eklenti sürümünde otomatik geri alma ve
çalışma zamanının kendini yerinde güncellemesi (bozuk sürüm reddi, denemede ölen sürümde geri dönüş).

## Tamamlanan adımlar (bu rapor dönemi)
| Adım | Commit | Bir cümle |
| --- | --- | --- |
| faz-2/04-geri-alma | 785b640 | `[health]` ölçütü; çökme/Hello yok → current eskiye, `update.json` |
| faz-2/05-calisma-zamani-guncelleme | 188d71e | `--version` ön sınaması, execve (aynı pid), denemede ölene geri dönüş |
| faz-2/06-faz2-kapisi | c3f53a0 | `gate-faz2` (6 denetim), x86_64/i686 + 3 VM |

## Ölçümler (kapı: results/2026-12-04-gate-faz2.json)
| Metrik | Değer | Önceki | Hedef |
| --- | --- | --- | --- |
| Kapı | 5/5 koşu geçti (x86_64, i686, armv7 VM 512/128 MB, aarch64 VM) | Faz 1: 5/5 | yeşil |
| Daemon RSS (1 eklenti) | x86_64 1044, i686 1064, armv7 VM 960, aarch64 VM 924 KB | 948 / 728 / 808 KB | ≤5 MB (kart: ölçülmedi) |
| Çalışma zamanı güncellemesinde eklenti kesintisi | x86 26–30 ms; VM 175–226 ms (emülasyon) | — | belgelenir |
| Rastgele SIGKILL'li kurulum | 50 öldürme (30 x86_64 + 20 VM'ler), 0 tutarsız | — | 0 |
| İkili boyutu (aarch64) | 908 KB | 761 KB (Faz 1 sonu) | küçük tut |

## Yeni kararlar
- D-055: sağlık ölçütü `[health]`; kötü sürüm silinir, `update.json`
- D-056: çalışma zamanı kendi slotunda; execve ile güncelleme; fd devri yok; tek ikili korunur

## Riskler ve açık konular
- Eklentiler çalışma zamanı güncellemesinde yeniden başlar (fd devri yok) → kesinti ölçülü; gerekirse Faz 4.
- Denemede ölen çalışma zamanının geri alınması servis yöneticisine (Restart=always) dayanır.
- Daemon büyüdü (paket/imza/kurulum ~150 KB) → hâlâ 1 MB altında; izlenecek.
- Anahtar dağıtımı/iptali yok (Faz 4). Kart ölçümü yok (D-049).

## Sıradaki
- Faz 3 (Yayın, sanal): sürüm derlemesi, kurulum betiği, belgeler, sanal saha denemesi, yayın kararı, kapı.
- Kullanıcıdan beklenen: kapı kararı (devam / yön değiştir / dur); Faz 3/05'te ad ve yayın kanalı.
