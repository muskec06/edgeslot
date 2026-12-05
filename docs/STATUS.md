# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-6/02b-mimari-basina-paket
**Rapor sayacı:** 2/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-05-faz-5-faz-sonu.md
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
| [02b-mimari-basina-paket](steps/faz-6/02b-mimari-basina-paket.md) | bekliyor |  |
| [03-ajan-oci](steps/faz-6/03-ajan-oci.md) | bekliyor |  |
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

### faz-5/06-faz5-kapisi — tamam (e8d394a)
- Ne var: scripts/gate_faz5.py (import_compare glibc, container_plugin, agent_memory, vm_init debian+alpine, gate_faz4 --skip-vm); gate_faz4 kayıt defterinin /v2/ cevabını bekliyor; docs/steps/faz-6/ taslağı; faz raporu
- Sonraki adımın kullanacağı: docs/steps/faz-6/01-kapsam.md (kullanıcı kararıyla güncellenir)
- Çalıştır: `python3 scripts/gate_faz5.py --out results/<ad>.json` (~14 dk; docker + podman servisi gerekir)
- Ölçüm: 6/6 geçti (results/2026-12-05-gate-faz5.json); ilk koşuda Faz 4 zincirinin OCI itmesi kayıt defteri hazır olmadan başladı (düzeltildi). Kart: ölçülmedi
- Açık/sorun: kapı docker, podman, qemu-system-x86_64, debootstrap ister (apt ile kuruldu; setup.sh'de yok)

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
