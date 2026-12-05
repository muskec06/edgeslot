# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-7/02-imaj-duzeni
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-05-faz-6-faz-sonu.md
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
| 7 | İmaj düzeni, düşük port, OCI farkı | 6 | aktif (D-090) |

## Faz 7

**İmaj dosya düzeni, düşük port, OCI farkı, kendini bulan programlar. Ana platform x86_64 (D-066). Kart yok (D-049).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-7/01-kapsam.md) | tamam | 02d5c7f |
| [02-imaj-duzeni](steps/faz-7/02-imaj-duzeni.md) | bekliyor |  |
| [03-dusuk-port](steps/faz-7/03-dusuk-port.md) | bekliyor |  |
| [04-oci-fark](steps/faz-7/04-oci-fark.md) | bekliyor |  |
| [05-postgres-yukleyici](steps/faz-7/05-postgres-yukleyici.md) | bekliyor |  |
| [06-faz7-kapisi](steps/faz-7/06-faz7-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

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

### faz-7/01-kapsam — tamam (02d5c7f)
- Ne var: D-090 (kapı: devam, kapsam taslaktaki gibi); Faz 6 tablosu ve eski notlar docs/history/faz-6.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-7/02-imaj-duzeni.md; import.rs; results/2026-12-05-import-batch.json
- Karar: filo paneli ve yayın yine ertelendi (kullanıcı kararı)
