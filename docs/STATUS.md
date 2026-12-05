# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-6/04-durum-raporu
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-05-faz-6-ara-1.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım)

## Fazlar

| Faz | Ad | Adım | Durum |
| --- | --- | --- | --- |
| 0 | Çekirdek kanıtı | 7 | tamam |
| 1 | Gerçek kart, gerçek protokol | 11 | tamam (sanal; kart ölçülmedi) |
| 2 | Paket ve güncelleme | 7 | tamam (sanal; kart ölçülmedi) |
| 3 | Yayın | 6 | tamam (sanal; yayın yapılmadı, D-062) |
| 4 | Depo, sanal kart v2, Docker içe aktarma | 9 | tamam (sanal; kart ölçülmedi) |
| 5 | glibc/podman imajları, ajan belleği, gerçek init | 6 | tamam (sanal; kart ölçülmedi) |
| 6 | Fark güncellemesi, OCI ajanı, durum raporu, import eksikleri | 6 | aktif (D-084) |

## Faz 6

**Fark güncellemesi, OCI kaynaklı ajan, durum raporu, import eksikleri (D-084). Ana platform x86_64 (D-066). Kart yok (D-049).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-6/01-kapsam.md) | tamam | 2bf483b |
| [02-delta-guncelleme](steps/faz-6/02-delta-guncelleme.md) | tamam | a22412e |
| [02b-mimari-basina-paket](steps/faz-6/02b-mimari-basina-paket.md) | tamam | e3ccd06 |
| [03-ajan-oci](steps/faz-6/03-ajan-oci.md) | tamam | 3509b8a |
| [04-durum-raporu](steps/faz-6/04-durum-raporu.md) | bekliyor |  |
| [05-import-eksikleri](steps/faz-6/05-import-eksikleri.md) | bekliyor |  |
| [06-faz6-kapisi](steps/faz-6/06-faz6-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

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

### faz-6/03-ajan-oci — tamam (3509b8a)
- Ne var: fetch.rs `Source::Oci`, `oci_namespace`, `oci_client`; oci.rs `push_index`/`read_index`/`retag`/`blob_raw`; repo.rs `Store` (`add_to`, `promote_in`, `load_from`, `save_to`, kanal etiketi); fleet_sim.py `--oci` (registry:2); ara rapor faz-6-ara-1
- Sonraki adımın kullanacağı: `--repo oci://host/ns` / `oci+http://`; dizin `<ns>/edgeslot-index:latest`
- Çalıştır: `python3 scripts/fleet_sim.py --oci --devices 5 --canary 2 --out results/<ad>.json` (docker gerekir)
- Ölçüm (x86): 5 cihaz 9/9; canary 3,3 s, terfiden sonra yayılma 3,5 s, geri alma 2,8 s (results/2026-12-05-fleet-oci.json). Kart: ölçülmedi
- Karar: D-087
- Açık/sorun: OCI'den fark/devam indirmesi yok
