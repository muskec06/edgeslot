# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-4/06-docker-arastirma
**Rapor sayacı:** 2/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-04-faz-4-ara-1.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062)

## Fazlar

| Faz | Ad | Adım | Durum |
| --- | --- | --- | --- |
| 0 | Çekirdek kanıtı | 7 | tamam |
| 1 | Gerçek kart, gerçek protokol | 11 | tamam (sanal; kart ölçülmedi) |
| 2 | Paket ve güncelleme | 7 | tamam (sanal; kart ölçülmedi) |
| 3 | Yayın | 6 | tamam (sanal; yayın yapılmadı, D-062) |
| 4 | Depo, sanal kart v2, Docker içe aktarma | 8 | aktif (D-065) |

## Faz 4

**Depo, sanal kart v2, Docker içe aktarma (D-065). Ana platform x86_64, ARM VM'leri kapıda (D-066). Kart yok (D-049).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-4/01-kapsam.md) | tamam | 53bc021 |
| [02-sanal-kart-v2](steps/faz-4/02-sanal-kart-v2.md) | tamam | 02c9eff |
| [03-paket-deposu](steps/faz-4/03-paket-deposu.md) | tamam | 75ae908 |
| [04-oci](steps/faz-4/04-oci.md) | tamam | edbf096 |
| [05a-cekme-guncelleme](steps/faz-4/05a-cekme-guncelleme.md) | tamam | 0b65759 |
| [05b-ajan-kurulum](steps/faz-4/05b-ajan-kurulum.md) | tamam | 6dbb6a9 |
| [06-docker-arastirma](steps/faz-4/06-docker-arastirma.md) | bekliyor |  |
| [07-docker-import](steps/faz-4/07-docker-import.md) | bekliyor |  |
| [08-faz4-kapisi](steps/faz-4/08-faz4-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-4/04-oci — tamam (edbf096)
- Ne var: crates/edgeslot-tool/src/oci.rs (Reference, Client::push/resolve/pull; token akışı, EDGESLOT_REGISTRY_AUTH), http.rs `request()` + https için sistem curl, fetch.rs `commit()`; CLI `edgeslot push|pull [--install]`; docs/REPO.md OCI bölümü
- Sonraki adımın kullanacağı: `fetch::read_index/fetch`, `oci::Client::pull`, `install::install`; ajan kaynağı depo URL'i veya OCI referansı olabilir
- Çalıştır: `cargo test -p edgeslot-tool` (6+3 birim, 8 depo + 3 OCI tümleşik)
- Ölçüm: registry:2 kapsayıcısıyla push → pull --install çalıştı; Docker Hub alpine (https+token) "not an Edgeslot package (image index)" ile reddedildi (x86)
- Karar: D-071 (https curl ile; D-069'u değiştirdi), D-072 (serde_json yalnız araçta), D-073 (tek katmanlı OCI artifact)
- Açık/sorun: etiketlerde serial yok (eski etiket geri oynatılabilir; @sha256 önerilir); DECISIONS.md aktif kararlarla 79 satır (değişmişler arşivde)

### faz-4/05a-cekme-guncelleme — tamam (0b65759)
- Ne var: crates/edgeslot-tool/src/agent.rs (Agent::round, check_reports), CLI `edgeslot agent` ve `repo promote --reports --min-ok`; scripts/fleet_sim.py (gerçek edgeslotd + ajanlar; check'te 5 cihaz); REPO.md "Pull updates"
- Sonraki adımın kullanacağı: `edgeslot agent --repo URL --channel C --every S --runtime-root R --report DIR|URL`; `--once` ile ilk kurulum
- Çalıştır: `python3 scripts/fleet_sim.py --out results/<ad>.json` (~40 sn)
- Ölçüm: 20 cihaz (4 canary), 1 sn yoklama: terfiden sonra yayılma 3,5 sn; kötü sürüm 2,9 sn'de canary'de geri alındı, terfi reddedildi; runtime güncellemesi 4,7 sn, pid aynı; ajan RSS ~3,7 MB, edgeslotd ~2,9 MB; toplam trafik 38 MB/1250 istek (x86 kapsayıcı; results/2026-12-04-x86-fleet-sim-20.json). Kart: ölçülmedi
- Karar: adım 05a/05b diye bölündü (kurulum entegrasyonu + VM cihazı 05b'de); ilk kurulum `agent --once` ile (edgeslotd run boş kökle başlamıyor)
- Açık/sorun: ajan RSS'i edgeslotd'den büyük (serde_json + std HTTP); 1 sn yoklama yalnızca test için, varsayılan 300 sn

### faz-4/05b-ajan-kurulum — tamam (6dbb6a9)
- Ne var: release.sh `edgeslot-<sürüm>-<arch>`; install.sh `--repo --want --repo-key --channel --every` (ilk tur + edgeslot-agent servisi, kaldırmada temizlik); packaging/edgeslot-agent.service; edgeslotd run boş kökle başlar; scripts/vm_fleet.sh (virtio_pci/virtio_net, 10.0.2.2); fleet_sim.py `--vm`, rapor PUT
- Sonraki adımın kullanacağı: `edgeslot repo add` + ajan zinciri (import edilen paketler aynı yoldan dağıtılır)
- Çalıştır: `python3 scripts/fleet_sim.py --devices 5 --canary 2 --vm armv7` (~15 dk)
- Ölçüm: armv7 VM cihazı (256 MB, emülasyon) 10/10: ilk kurulum 12,3 sn, iyi sürüm canary 6,0 sn, kötü sürüm geri alındı, runtime 1.0.1 tutuldu; VM'de ajan RSS 928 KB, edgeslotd 944 KB (results/2026-12-04-x86-armv7vm-fleet-sim.json). Kart: ölçülmedi
- Karar: install.sh `--want` olmadan ajan yalnızca kurulu paketleri günceller; dizin imzası ayrı anahtarla olabilir (`--repo-key`)
- Açık/sorun: VM RSS'i x86'dan çok küçük (musl statik + 32 bit); install.sh ajan servisi gerçek systemd/OpenRC'de denenmedi (kapsayıcıda init yok)
