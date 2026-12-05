# Faz 7 — devir notları (arşiv)

## Faz 7

**İmaj dosya düzeni, düşük port, OCI farkı, kendini bulan programlar. Ana platform x86_64 (D-066). Kart yok (D-049).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-7/01-kapsam.md) | tamam | 02d5c7f |
| [02-imaj-duzeni](steps/faz-7/02-imaj-duzeni.md) | tamam | d596eeb |
| [03-dusuk-port](steps/faz-7/03-dusuk-port.md) | tamam | 3e8837d |
| [04-oci-fark](steps/faz-7/04-oci-fark.md) | tamam | 04466d2 |
| [05a-kendini-bulma](steps/faz-7/05a-kendini-bulma.md) | tamam | 6fd5b68 |
| [05b-postgres-agaci](steps/faz-7/05b-postgres-agaci.md) | tamam | d2f21b9 |
| [05c-ilk-acilis](steps/faz-7/05c-ilk-acilis.md) | tamam | bf64aba |
| [06-faz7-kapisi](steps/faz-7/06-faz7-kapisi.md) | tamam | ddf4bec |

### faz-7/01-kapsam — tamam (02d5c7f)
- Ne var: D-090 (kapı: devam, kapsam taslaktaki gibi); Faz 6 tablosu ve eski notlar docs/history/faz-6.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-7/02-imaj-duzeni.md; import.rs; results/2026-12-05-import-batch.json
- Karar: filo paneli ve yayın yine ertelendi (kullanıcı kararı)

### faz-7/02-imaj-duzeni — tamam (d596eeb)
- Ne var: manifest `work_dirs`; supervisor.rs `make_work_dirs` (O_NOFOLLOW), `link_slot` (`.slot`); import.rs `config_paths`, `relocate`, `copy_tree`, `default_config`
- Sonraki adımın kullanacağı: `work_dirs`, `.slot/files/...` göreli yolları; DOCKER.md neden tablosu
- Çalıştır: `python3 scripts/import_batch.py --out results/<ad>.json` (~10 dk)
- Ölçüm (x86): değişikliksiz çalışan 5→8/20 (prometheus, loki, mosquitto eklendi) (results/2026-12-05-import-batch-layout.json). Kart: ölçülmedi
- Karar: D-091
- Açık/sorun: vector bayrağı metinde görünmüyor; telegraf imaj yapılandırmasında çıkış yok; 4 imaj düşük port (03)

### faz-7/03-dusuk-port — tamam (3e8837d)
- Ne var: manifest `needs.bind_low_ports` (yalnız net open); supervisor.rs `ChildSetup.bind_low` (keep-caps → setuid → capset → ambient); import 1024 altı portta yazar; testee `low-port-probe`
- Sonraki adımın kullanacağı: değişmedi; import_batch sonuçları results/2026-12-05-import-batch-lowport.json
- Çalıştır: `cargo test -p edgeslotd --test sandbox low_ports` (root gerekir)
- Ölçüm (x86): değişikliksiz çalışan 8→11/20 (caddy, traefik, coredns). Kart: ölçülmedi
- Karar: D-092 (D-089'un port kısmı değişti)
- Açık/sorun: nginx derlenmiş `/etc/nginx/nginx.conf` yolunu arıyor (`-c` gerekir)

### faz-7/04-oci-fark — tamam (04466d2)
- Ne var: oci.rs `CHUNKS_TYPE` ikinci katman, `blob_get`, `blob_range`, `chunk_list`; fetch.rs `Remote` (Http/Oci: get, range, chunk_list); http.rs `get_range_with`, `check_get`, curl stdout akışı
- Sonraki adımın kullanacağı: değişmedi; `delta_measure.py --oci`
- Çalıştır: `python3 scripts/delta_measure.py --oci --split --out results/<ad>.json` (docker gerekir)
- Ölçüm (x86, bayt makineden bağımsız): OCI'de HTTP ile aynı tasarruf; yapılandırma değişikliği %98.9, fluent-bit %39.7; sürüm başına ~2 KB başlık (results/2026-12-05-delta-oci.json). Kart: ölçülmedi
- Karar: D-093 (eski `edgeslot` sürümleri iki katmanlı artefaktı reddeder; yayın yok, D-062)
- Açık/sorun: `edgeslot pull` (tek referans) hâlâ bütün dosya indirir

### faz-7/05a-kendini-bulma — tamam (6fd5b68)
- Ne var: import.rs `set_interp` (PT_INTERP yerinde), Musl/Glibc kolu doğrudan exec (yedek: yükleyici); manifest `exec_files`; package.rs kurulumda 0755
- Sonraki adımın kullanacağı: `exec_files`, `.slot/arch/<arch>/ld`; postgres günlüğü: `/usr/local/lib/postgresql` yok
- Çalıştır: `python3 scripts/import_batch.py --only postgres`
- Ölçüm (x86): 11/20 değişmedi (results/2026-12-05-import-batch-selfexe.json). Kart: ölçülmedi
- Karar: D-094; adım bölündü (05b: postgres kurulum ağacı + initdb); ara rapor docs/reports/2026-12-05-faz-7-ara-1.md
- Açık/sorun: LD_LIBRARY_PATH alt süreçlere geçer

### faz-7/05b-postgres-agaci — tamam (d2f21b9)
- Ne var: package.rs `exec_for`, `ARCH_VAR` (exec göreli yol + `${ARCH}`); manifest `exec_path` mimari çözer; import.rs `install_tree`; scripts/postgres_check.py
- Sonraki adımın kullanacağı: `postgres_check.py` (initdb adımı 05c'de kalkmalı); paket exec `arch/${ARCH}/usr/local/bin/postgres`
- Çalıştır: `python3 scripts/postgres_check.py --out results/<ad>.json` (root + docker)
- Ölçüm (x86): bir kez hazırlanan veri klasörüyle 5432 0,2 s'de açık, SQL cevap veriyor (results/2026-12-05-postgres-check.json). Kart: ölçülmedi
- Karar: D-095; adım bölündü (05c: ilk açılış — initdb, soket dizini, parola)
- Açık/sorun: Unix soket dizini derlenmiş `/run/postgresql` (host'un); şimdilik initdb ayarıyla veri klasörüne

### faz-7/05c-ilk-acilis — tamam (bf64aba)
- Ne var: manifest `Init` (`[init]`), `Loaded::path_of`; supervisor `initializing`, `INIT_DONE`; import `--init`, ICU_DATA taşıma; http.rs curl hata yarışı düzeltildi (`in_body`)
- Sonraki adımın kullanacağı: `scripts/postgres_check.py` (kapıya girebilir); `--init`
- Çalıştır: `python3 scripts/postgres_check.py --out results/<ad>.json` (root + docker)
- Ölçüm (x86): boş veri klasörü → initdb + 5432 1,0 s, SQL cevap; paket 72 MB (ICU verisi 33 MB) (results/2026-12-05-postgres-init.json). Kart: ölçülmedi
- Karar: D-096
- Açık/sorun: import_batch seçeneksiz koşar, postgres orada hâlâ "crashes" (initdb yok); run.json `last_exit` init'in çıkışını gösterir

### faz-7/06-faz7-kapisi — tamam (ddf4bec)
- Ne var: scripts/gate_faz7.py (import_batch, delta --oci --split, postgres_check, fleet_sim --oci 5 cihaz, agent_memory); faz raporu; docs/steps/faz-8/ taslağı
- Sonraki adımın kullanacağı: docs/steps/faz-8/01-kapsam.md (kullanıcı kararıyla güncellenir)
- Çalıştır: `python3 scripts/gate_faz7.py --out results/<ad>.json` (~12 dk; root + docker)
- Ölçüm: 5/5 geçti (results/2026-12-05-gate-faz7.json); 11/20 imaj, postgres 1,2 s. Kart: ölçülmedi
- Açık/sorun: yok (kapı kararı: Devam, D-097)
