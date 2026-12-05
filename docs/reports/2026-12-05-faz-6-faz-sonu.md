# Edgeslot ilerleme raporu — 2026-12-05 — faz-6 faz sonu

En fazla 40 satır. Ham veri: `python3 scripts/progress.py`, results/2026-12-05-gate-faz6.json.

## Özet
Faz 6 kapısı 6/6 koşuda geçti (x86 ve registry:2; kart: ölçülmedi). Fark indirmesi ve mimari başına paket, cihaza giden baytı ~3 kat azalttı. Depo artık bir OCI ad alanı olabiliyor. Ajan raporu yeniden başlatma, son çıkış ve bellek taşıyor; bu sayede deneme süresini geçip sonra çöken bir sürüm terfide durduruluyor. Toplu denemede 20 dönüştürülebilir imajdan 5'i hiçbir seçenek vermeden çalıştı; diğerlerinin nedenleri ölçüldü.

## Tamamlanan adımlar (bu rapor dönemi)
| Adım | Commit | Bir cümle |
| --- | --- | --- |
| faz-6/04-durum-raporu | c2b28b3 | `run.json`, raporda `run`, `promote --max-restarts` |
| faz-6/05-import-eksikleri | b09d0b0 | `[env]` içinde `${SLOT_DIR}`, Env dosya taşıma, NSS, `--lib`; 20 imaj denemesi |
| faz-6/06-faz6-kapisi | (bu commit) | `gate_faz6.py`: delta, oci, status, import, glibc, ajan |

## Ölçümler (kapı: results/2026-12-05-gate-faz6.json)
| Metrik | Değer | Önceki | Hedef |
| --- | --- | --- | --- |
| Kapı | 6/6 koşu geçti | Faz 5: 6/6 | yeşil |
| Test sayısı | 174 / yeşil (workspace, x86) | 172 | yeşil |
| Daemon boşta (x86 musl) | 1044 KB | 1,04 MB | ≤5 MB (kart: ölçülmedi) |
| Ajan (musl / glibc), tepe | 1,36 / 3,06 MB | 1,13 / 3,0 MB | ≤ 2× edgeslotd |
| Cihaza giden: nats / fluent-bit yaması | 14,8 / 42,6 MB | 42,8 / 199 MB | — |
| OCI deposu, 5 cihaz: canary / yayılma / geri alma | 4,3 / 4,5 / 2,8 s | — | yeşil |
| Çöken sürüm raporda | 9–10 s | yoktu | yeşil |
| Değişikliksiz çalışan imaj | 5 / 20 | ölçülmemişti | ölçülü |
| glibc başlama (fluent-bit / promtail) | 22 / 42 ms (Docker 309 / 441) | 23 / 53 ms | — |

## Yeni kararlar
- D-088: `run.json` ve `--max-restarts`.
- D-089: `[env]` genişletmesi, Env dosya taşıma, glibc çalışma anı kütüphaneleri; 1024 altı porta yetki yok.

## Riskler ve açık konular
- 15/20 imaj seçenek istiyor: imajın dosya düzeni (volume, /etc config), düşük port, sandbox yolları. postgres yükleyici yüzünden kendini bulamıyor. → Faz 7 taslağı 02, 03 ve 05.
- OCI ve https yolunda fark/devam indirmesi yok. → Faz 7 taslağı 04.
- Gerçek kart yok; bütün sayılar x86 ya da öykünme.

## Sıradaki
- Faz 7 taslağı (docs/steps/faz-7/): imaj düzeni, düşük port, OCI farkı, postgres yükleyicisi, kapı.
- Kullanıcıdan beklenen: kapı kararı (devam / yön değiştir / dur). Filo paneli ve yayın hâlâ ertelenmiş durumda.
