# Edgeslot ilerleme raporu — 2026-12-05 — Faz 7 faz sonu

## Özet
Faz 7 kapısı 5/5 geçti (results/2026-12-05-gate-faz7.json, x86_64 + registry:2; kart: ölçülmedi). Seçeneksiz çalışan imaj 5'ten 11/20'ye çıktı (caddy, traefik, coredns düşük portla). postgres 16 `--init` ile boş veri klasöründen SQL'e cevap veriyor. OCI deposu HTTP ile aynı fark ve devam indirmesini yapıyor.

## Tamamlanan adımlar (ara rapordan beri)
| Adım | Commit | Bir cümle |
| --- | --- | --- |
| 05a-kendini-bulma | 6fd5b68 | PT_INTERP `.slot/arch/<arch>/ld`, doğrudan exec, `exec_files` |
| 05b-postgres-agaci | d2f21b9 | exec göreli yol + `${ARCH}`; lib/share ağacı düzeniyle |
| 05c-ilk-acilis | bf64aba | `[init]` bir kez çalışır; import `--init`; ICU verisi |
| 06-faz7-kapisi | (bu push) | gate_faz7.py 5/5; Faz 8 taslağı |

## Ölçümler (kapı)
| Metrik | Değer | Önceki | Hedef |
| --- | --- | --- | --- |
| Kapı | 5/5 koşu geçti | Faz 6: 6/6 | yeşil |
| Test sayısı | 372 / yeşil (check.sh) | 366 (ara rapor) | yeşil |
| Seçeneksiz çalışan imaj | 11 / 20 | 5 / 20 (Faz 6 sonu) | ≥ 11 |
| OCI fark: yalnız manifest / fluent-bit | %98,9 / %39,9 tasarruf | bütün dosya | HTTP ile aynı |
| postgres boş klasör → 5432 | 1,2 s (initdb dahil), SQL cevap | çalışmıyordu | yeşil |
| OCI filo, 5 cihaz: canary / yayılma / geri alma | 4,3 / 4,5 / 2,8 s | 4,3 / 4,5 / 2,8 s | yeşil |
| Ajan tepe bellek (musl / glibc) | 1,29 / 3,11 MB | 1,36 / 3,06 MB | ≤ 2× edgeslotd |

## Yeni kararlar
- D-095: paket `exec` göreli yol + `${ARCH}`; import kurulum ağacını düzeniyle taşır.
- D-096: `[init]` ilk açılış komutu; import `--init`; ICU verisi taşınır.
- (D-091–D-094 ara raporda.)

## Riskler ve açık konular
- Derlenmiş mutlak yollar (nginx config, postgres soket dizini) yeniden yazma/argümanla aşılıyor → Faz 8 taslağı 02 (bağlama ile imaj görünümü).
- Kalan 9 imajın çoğu tek seçenekle çalışır ama kullanıcı bulmak zorunda → taslak 03 (`import --try`).
- `edgeslot pull` fark yapmıyor → taslak 04. Bütün sayılar x86; ARM yalnız çapraz derleme → taslak 05 (öykünme).
- Gerçek kart yok (D-049); yayın ve filo paneli ertelenmiş (D-062).

## Sıradaki
- Faz 8 taslağı (docs/steps/faz-8/): imaj görünümü, import denemesi, pull farkı, ARM öykünmesi, kapı.
- Kullanıcıdan beklenen: kapı kararı (devam / yön değiştir / dur).
