# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-7/05c-ilk-acilis
**Rapor sayacı:** 1/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-05-faz-7-ara-1.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2)

## Fazlar

| Faz | Ad | Adım | Durum |
| --- | --- | --- | --- |
| 0 | Çekirdek kanıtı | 7 | tamam |
| 1 | Gerçek kart, gerçek protokol | 11 | tamam (sanal; kart ölçülmedi) |
| 2 | Paket ve güncelleme | 7 | tamam (sanal; kart ölçülmedi) |
| 3 | Yayın | 6 | tamam (sanal; yayın yapılmadı, D-062) |
| 4 | Depo, sanal kart v2, Docker içe aktarma | 9 | tamam (sanal; kart ölçülmedi) |
| 5 | glibc/podman imajları, ajan belleği, gerçek init | 6 | tamam (sanal; kart ölçülmedi) |
| 6 | Fark güncellemesi, OCI ajanı, durum raporu, import eksikleri | 7 | tamam (sanal; kart ölçülmedi) |
| 7 | İmaj düzeni, düşük port, OCI farkı | 8 | aktif (D-090) |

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
| [05c-ilk-acilis](steps/faz-7/05c-ilk-acilis.md) | bekliyor |  |
| [06-faz7-kapisi](steps/faz-7/06-faz7-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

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
