# Faz 27 — devir notları (arşiv)

### faz-27/01-kilit-parcalari — tamam (f395593)
- Ne var: fleet history.rs `CHUNK` 256 → 32; metrics.rs `encode` kilit altında yalnız parçanın kopyası (`Series`/`Field`/`Ring` Clone), kodlama kilit dışında; examples/history_size.rs `by_chunk` (parça boyutuna göre kilit ve süre)
- Sonraki adımın kullanacağı: yok
- Çalıştır: `python3 scripts/history_load.py --seconds 180 --trials normal`
- Ölçüm (x86, 10k cihaz, 10 s'de bir yazım, aynı koşu): p99 sessiz 1,43 / idle 1,75 / normal 1,42 ms (önce 10,6 ms); en kötü 42 ms (önce 373); kilit tutma 0,24 ms (yalıtık); kodlama ~%30 uzun
- Karar: yok
- Açık: anlık görüntü sırasında bellek tepesi ~2 × 294 MB (örneklemede 1,13 GB, bitişte 567 MB; yeni değil, artık görülüyor); varsayılan 300 s ayrı ölçülmedi

### faz-27/02-test-gecici-klasorleri — tamam (1676371)
- Ne var: scripts/check.sh 2 saattir dokunulmamış `/tmp/es.????` (eski başarısız koşuların klasörleri) silinir, tutulanın boyutu yazılır; scripts/gate_faz23.py `cargo_tests` ayrı TMPDIR'da koşar ve siler (tüm kapılar bunu kullanır)
- Sonraki adımın kullanacağı: yok
- Çalıştır: `bash scripts/check.sh` (son satırlarda "info tmp: ...")
- Ölçüm: elle `cargo test --workspace` 108 klasör / 219 MB bırakıyor; 15 başarısız check klasörü 5,3 GB'tı; kapı yolu artık 0 bırakıyor (x86)
- Karar: D-184 (adım dosyasındaki "Drop'lu yardımcı" yerine)
- Açık: elle `cargo test` hâlâ /tmp'ye yazar (`TMPDIR=$(mktemp -d) cargo test` önerilir)

## Faz 27 tablosu

**Güvenin kalıntıları: geçmiş kodlamasında daha kısa kilit, testlerin geçici klasörleri, onayın yapılandırma ve toplu eylemlere yayılması, denetim zincirini dışarıda sabitleme (kapı kararı: devam, D-183). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kilit-parcalari](steps/faz-27/01-kilit-parcalari.md) | tamam | (f395593) |
| [02-test-gecici-klasorleri](steps/faz-27/02-test-gecici-klasorleri.md) | tamam | (1676371) |
| [03-onay-kapsami](steps/faz-27/03-onay-kapsami.md) | tamam | (336bfc8) |
| [04-zincir-sabitleme](steps/faz-27/04-zincir-sabitleme.md) | tamam | (25ed92a) |
| [05-faz27-kapisi](steps/faz-27/05-faz27-kapisi.md) | tamam | (77c615e) |

### faz-27/03-onay-kapsami — tamam (336bfc8)
- Ne var: fleet approval.rs (`note`, `may`, `with`: dört göz kuralları, rollouts.rs de kullanıyor); configs.rs `ConfigSet.pending`, `decide_config` (`POST /configs/<id>/approve|reject`), `--require-approval` ile yeni küme/revizyon/geri alma öneri olur; panelde öneri bandı + Onayla/Reddet/Geri çek
- Sonraki adımın kullanacağı: store.rs `event_log()`, edgeslotd sign.rs `events_text`
- Çalıştır: `cargo test -p edgeslot-fleet --lib a_revision_waits_for_another_admin`
- Ölçüm: yok
- Karar: D-185
- Açık: eylemler (restart, reboot) onaysız: tek cihazlık, toplu yol yok

### faz-27/04-zincir-sabitleme — tamam (25ed92a)
- Ne var: fleet anchor.rs (`App::anchor_tick`, `Anchors`), store.rs `event_head()` (satır sayısı bellekte, dönüşümde düşülür); `serve --audit-anchor-every <s> --audit-anchor-url <webhook>`; edgeslot-tool audit.rs `check_anchor` → `Anchored::{Found, RotatedOut}`; `verify-events --anchor <dosya>...`
- Sonraki adımın kullanacağı: stdout'taki `{"anchor":...}` satırı; kapı için gerçek HTTP dışa aktarım + yeniden yazım
- Çalıştır: `edgeslot verify-events export.jsonl --server-key <hex> --anchor a.json`
- Ölçüm: yok (uçtan uca elle: stdout + yerel webhook özeti aldı, x86)
- Karar: D-186
- Açık: dönüşümle düşen satırlar denetlenmez; zamanları kaydıran yeniden yazım en yeni başla yakalanır

### faz-27/05-faz27-kapisi — tamam (77c615e)
- Ne var: scripts/gate_faz27.py (yük ≤2× sessiz; `/tmp` temizliği; gerçek HTTP'de yapılandırma onayı; sabitleme: stdout + webhook, `--anchor` ile diskte yeniden yazım yakalanır; Faz 26/24 kontrolleri; birim; boyut); results/2026-12-12-gate-faz27.json; Faz 28 adım dosyaları
- Sonraki adımın kullanacağı: scripts/history_load.py, examples/history_size.rs, history.rs `snapshot`/`seal`
- Çalıştır: `python3 scripts/gate_faz27.py --quick`
- Ölçüm (x86): 11/11; nabız p99 sessiz 1,80 / yazarken 1,92 ms; kilit ≤1 ms
- Karar: D-187
- Açık: toplu eylem yolu yok (faz-28/02)
