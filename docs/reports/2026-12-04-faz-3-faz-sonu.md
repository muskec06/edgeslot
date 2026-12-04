# Edgeslot ilerleme raporu — 2026-12-04 — faz-3 faz sonu

## Özet
Faz 3 kapısı sanal donanımda (D-049) 5 koşunun hepsinde geçti: yalnızca yayın dosyalarıyla kurulum,
örnek zincir, iyi/kötü eklenti güncellemesi, çalışma zamanının yerinde güncellenmesi, kaldırma.
README hızlı başlangıcı kurulu ikiliyle çalışıyor. Yayın kullanıcı kararıyla yapılmadı (D-062).

## Tamamlanan adımlar (bu rapor dönemi)
| Adım | Commit | Bir cümle |
| --- | --- | --- |
| faz-3/05-yayin-karari | 8ee557d | Ad Edgeslot, kanal GitHub Releases, şimdilik yayın yok (D-062) |
| faz-3/06-faz3-kapisi | 657e757 | `gate_faz3`: 10 denetim, x86_64/i686 + 3 VM; Faz 4 taslağı |

## Ölçümler (kapı: results/2026-12-04-gate-faz3.json)
| Metrik | Değer | Önceki | Hedef |
| --- | --- | --- | --- |
| Kapı | 5/5 koşu geçti (x86_64, i686, armv7 VM 512/128 MB, aarch64 VM) | Faz 2: 5/5 | yeşil |
| Daemon RSS (2 eklentili örnek zincir) | x86_64 1064, i686 1072, armv7 VM 956, aarch64 VM 932 KB | 1044 / 1064 / 960 / 924 KB | ≤5 MB (kart: ölçülmedi) |
| Kurulum (`install.sh`, örneklerle) | x86 0,14–0,16 s; VM 1,5–2,0 s (emülasyon) | — | — |
| Açılıştan zincir çalışır | x86 0,21 s; VM 1,4–1,6 s (emülasyon) | — | — |
| Uzun koşu (armv7 VM 128 MB) | 4 sa + 2 sa, 87/87 olay, RSS/fd düz | — | sızıntı yok |
| Docker karşılaştırması (x86) | RSS 2,5 vs 190 MB; açılış 13 vs 740 ms | — | — |
| İkili boyutu (aarch64) | 908 KB | 908 KB | küçük tut |

## Yeni kararlar
- D-061: 6 saat şartı iki kesik koşuyla karşılanmış sayıldı (bulut kapsayıcısı boşta yeniden başlıyor).
- D-062: Ad Edgeslot, kanal GitHub Releases, şimdilik yayın yok.
- (Ara raporda: D-058 sürüm derlemesi, D-059 install.sh, D-060 kök dosya sistemi kipi yok.)

## Riskler ve açık konular
- Hiçbir sayı kartta ölçülmedi → kart gelirse `scripts/board_run.sh`.
- systemd/OpenRC servis yolu gerçek servis yöneticisinde sınanmadı.
- Ad/marka çakışma araması yapılmadı → kullanıcıda.
- Faz 4 dış hizmet/ürün kararı gerektiriyor (sunucu lisansı, barındırma) → kullanıcı, faz-4/01.

## Sıradaki
- Faz 4 (Filo yönetimi): 01 kapsam kararı, cihaz kimliği, güncelleme dağıtımı, izleme, anahtar yönetimi, panel, kapı.
- Kullanıcıdan beklenen: kapı kararı (devam / yön değiştir / dur); devamda faz-4/01 kapsam seçimi.
