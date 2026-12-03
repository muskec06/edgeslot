# 01a — armv7 emülatör koşusu (kartsız)

**Amaç:** Kart yokken Faz 0 kapı zincirini armv7 ikilileriyle qemu üzerinde koşturup ARM'da
işlevsel doğruluğu kanıtlamak. Ölçüm değil: emülatör sayıları kart sayısı yerine yazılmaz.

**Oku:** scripts/gate_faz0.py, scripts/board_run.sh.

**Yapılacaklar**
- `gate_faz0.py`: `--prebuilt <dizin>` (cargo yok), `--machine <etiket>`, `--no-memory`
  (emülatörde RSS qemu'nun kendisini ölçer → "ölçülmedi").
- `scripts/emu_gate.sh`: armv7 musl çapraz derleme + qemu-user (binfmt) ile kapı;
  sonuç `results/<tarih>-qemu-armv7-gate.json`, etiket "emülatör, kart değil".
- qemu-user'ın desteklemediği sistem çağrıları (ör. yeni mount API) belgelenir.
- Tam sistem emülasyonu (qemu-system-arm) bu adımda yok: gerekirse ayrı adım.

**Bitti sayılır:** Emülatörde kapı sonucu repoda; eksik kalanlar devir notunda.

**Kapsam dışı:** Kart ölçümü (01b), Docker.
