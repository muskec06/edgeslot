# Faz 6 — eski devir notları

### faz-6/01-kapsam — tamam (2bf483b)
- Ne var: D-084 (kapı: devam, kapsam taslaktaki gibi); docs/steps/faz-6/ 02–06; Faz 5 tablosu docs/history/faz-5.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-6/02-delta-guncelleme.md; fetch.rs, repo.rs, index.rs
- Karar: filo paneli ve yayın yine ertelendi (kullanıcı kararı)

### faz-6/02-delta-guncelleme — tamam (a22412e)
- Ne var: crates/edgeslot-tool/src/delta.rs (gear CDC `chunks`, `plan`, `assemble`), http.rs `get_range` (fazla gelen yanıtı keser), fetch.rs `try_delta` + bütün indirmeye düşüş, repo add `.chunks`, ajan `prune` (current/previous dışı önbellek silinir); scripts/delta_measure.py
- Sonraki adımın kullanacağı: `delta::chunks/render/parse`; `Fetched.delta`; önbellekte `<sha>.chunks`
- Çalıştır: `python3 scripts/delta_measure.py --out results/<ad>.json` (~15 dk, imaj indirir)
- Ölçüm: yalnız sürüm numarası değişince %99,6 tasarruf; fluent-bit (glibc kütüphaneleri) %37; Go statik (nats, node-exporter) ve mosquitto %0 (+28 KB liste) (results/2026-12-05-delta-download.json)
- Karar: D-085; 02b eklendi (paket her mimariyi taşıyor, cihaz ~3 kat indiriyor)
- Açık/sorun: https (curl) yolunda aralık yanıtı önce dosyaya iner; fleet_sim sunucusu aralık desteklemiyor (bütün indirmeye düşer)

### faz-6/02b-mimari-basina-paket — tamam (e3ccd06)
- Ne var: index.rs (`HEADER_SPLIT` "edgeslot-index 2", kesişmeyen mimarili yinelenen sürüm, `resolve` en dar paket), repo.rs `add` (ek paket yolu `pkgs/<ad>-<sürüm>-<arch+arch>.slot`) ve `promote` (tüm paketler), import.rs `split`/`pack_out`/`split_path`, CLI `--split`; delta_measure.py `--split`
- Sonraki adımın kullanacağı: `Index::resolve` (mimariye göre girdi), `import::Imported.files`
- Çalıştır: `python3 scripts/delta_measure.py --split --out results/<ad>.json` (~15 dk)
- Ölçüm (x86_64 cihaz, bayt makineden bağımsız): fark + kendi mimarisi: nats 42,8→14,8 MB, fluent-bit 126→42,6 MB, mosquitto 18,1→6,4 MB (results/2026-12-05-delta-split.json)
- Karar: D-086
