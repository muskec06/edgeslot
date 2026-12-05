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

## Faz 6

**Fark güncellemesi, OCI kaynaklı ajan, durum raporu, import eksikleri (D-084). Ana platform x86_64 (D-066). Kart yok (D-049).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-6/01-kapsam.md) | tamam | 2bf483b |
| [02-delta-guncelleme](steps/faz-6/02-delta-guncelleme.md) | tamam | a22412e |
| [02b-mimari-basina-paket](steps/faz-6/02b-mimari-basina-paket.md) | tamam | e3ccd06 |
| [03-ajan-oci](steps/faz-6/03-ajan-oci.md) | tamam | 3509b8a |
| [04-durum-raporu](steps/faz-6/04-durum-raporu.md) | tamam | c2b28b3 |
| [05-import-eksikleri](steps/faz-6/05-import-eksikleri.md) | tamam | b09d0b0 |
| [06-faz6-kapisi](steps/faz-6/06-faz6-kapisi.md) | tamam | (e0b3734) |

### faz-6/03-ajan-oci — tamam (3509b8a)
- Ne var: fetch.rs `Source::Oci`, `oci_namespace`, `oci_client`; oci.rs `push_index`/`read_index`/`retag`/`blob_raw`; repo.rs `Store` (`add_to`, `promote_in`, `load_from`, `save_to`, kanal etiketi); fleet_sim.py `--oci` (registry:2); ara rapor faz-6-ara-1
- Sonraki adımın kullanacağı: `--repo oci://host/ns` / `oci+http://`; dizin `<ns>/edgeslot-index:latest`
- Çalıştır: `python3 scripts/fleet_sim.py --oci --devices 5 --canary 2 --out results/<ad>.json` (docker gerekir)
- Ölçüm (x86): 5 cihaz 9/9; canary 3,3 s, terfiden sonra yayılma 3,5 s, geri alma 2,8 s (results/2026-12-05-fleet-oci.json). Kart: ölçülmedi
- Karar: D-087
- Açık/sorun: OCI'den fark/devam indirmesi yok

### faz-6/04-durum-raporu — tamam (c2b28b3)
- Ne var: supervisor.rs `write_run_files` (+`rss_kb`, `restarts_at_load`), install.rs `RUN_FILE`/`write_run`; ajan raporunda `run`; agent.rs `check_reports_with` + CLI `--max-restarts`; fleet_sim 5. aşama (deneme süresini geçip çöken 1.3.0); REPO.md "Report format"
- Sonraki adımın kullanacağı: `<slot>/run.json` alanları (REPO.md)
- Çalıştır: `python3 scripts/fleet_sim.py --out results/<ad>.json` (20 cihaz, ~1,5 dk)
- Ölçüm (x86): 20 cihaz 12/12; çökmeler 10,8 s'de raporda; rapor en çok 1013 B; edgeslotd medyan 2,96 MB (results/2026-12-05-fleet-restarts.json). Kart: ölçülmedi
- Karar: D-088

### faz-6/05-import-eksikleri — tamam (b09d0b0)
- Ne var: supervisor `[env]` içinde `${SLOT_DIR}`/`${ARCH}`; import.rs Env dosya yolunu `files/`'a taşır, `GLIBC_RUNTIME_LIBS`, `--lib`; scripts/import_batch.py (20 imaj, değişikliksiz)
- Sonraki adımın kullanacağı: `python3 scripts/import_batch.py` (kapı için)
- Çalıştır: `python3 scripts/import_batch.py --out results/<ad>.json` (~10 dk, imaj indirir)
- Ölçüm (x86): 20 imajdan 5'i değişikliksiz çalışıyor; nedenler DOCKER.md tablosunda (results/2026-12-05-import-batch.json). Kart: ölçülmedi
- Karar: D-089 (1024 altı port için yetki yok)
- Açık/sorun: postgres musl yükleyiciyle /proc/self/exe'den kendini bulamıyor; imaj volume/config yolları otomatik değil

### faz-6/06-faz6-kapisi — tamam (e0b3734)
- Ne var: scripts/gate_faz6.py (delta --split, fleet_sim --oci 5 cihaz, fleet_sim 20 cihaz + çöken sürüm, import_batch, import_compare glibc, agent_memory); faz raporu; docs/steps/faz-7/ taslağı
- Sonraki adımın kullanacağı: docs/steps/faz-7/01-kapsam.md (kullanıcı kararıyla güncellenir)
- Çalıştır: `python3 scripts/gate_faz6.py --out results/<ad>.json` (~15 dk; docker gerekir)
- Ölçüm: 6/6 geçti (results/2026-12-05-gate-faz6.json). Kart: ölçülmedi
- Açık/sorun: kapı kararı kullanıcıda
