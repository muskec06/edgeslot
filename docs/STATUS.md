# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-4/08-faz4-kapisi
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-05-faz-4-ara-2.md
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
| [06-docker-arastirma](steps/faz-4/06-docker-arastirma.md) | tamam | 090abe4 |
| [07-docker-import](steps/faz-4/07-docker-import.md) | tamam | d9603ab |
| [08-faz4-kapisi](steps/faz-4/08-faz4-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-4/05b-ajan-kurulum — tamam (6dbb6a9)
- Ne var: release.sh `edgeslot-<sürüm>-<arch>`; install.sh `--repo --want --repo-key --channel --every` (ilk tur + edgeslot-agent servisi, kaldırmada temizlik); packaging/edgeslot-agent.service; edgeslotd run boş kökle başlar; scripts/vm_fleet.sh (virtio_pci/virtio_net, 10.0.2.2); fleet_sim.py `--vm`, rapor PUT
- Sonraki adımın kullanacağı: `edgeslot repo add` + ajan zinciri (import edilen paketler aynı yoldan dağıtılır)
- Çalıştır: `python3 scripts/fleet_sim.py --devices 5 --canary 2 --vm armv7` (~15 dk)
- Ölçüm: armv7 VM cihazı (256 MB, emülasyon) 10/10: ilk kurulum 12,3 sn, iyi sürüm canary 6,0 sn, kötü sürüm geri alındı, runtime 1.0.1 tutuldu; VM'de ajan RSS 928 KB, edgeslotd 944 KB (results/2026-12-04-x86-armv7vm-fleet-sim.json). Kart: ölçülmedi
- Karar: install.sh `--want` olmadan ajan yalnızca kurulu paketleri günceller; dizin imzası ayrı anahtarla olabilir (`--repo-key`)
- Açık/sorun: VM RSS'i x86'dan çok küçük (musl statik + 32 bit); install.sh ajan servisi gerçek systemd/OpenRC'de denenmedi (kapsayıcıda init yok)

### faz-4/06-docker-arastirma — tamam (090abe4)
- Ne var: scripts/docker_survey.py (imajı dışa aktarır, tini/giriş betiğini geçip çalışan programın ELF'ini okur); docs/DOCKER.md (sınıflar + Docker→slot.toml eşleme tablosu)
- Sonraki adımın kullanacağı: DOCKER.md "Scope for 07"; results/2026-12-04-docker-survey.json (exec zinciri, env, port, volume)
- Çalıştır: `python3 scripts/docker_survey.py --out results/<ad>.json` (~25 dk, ~6 GB indirme)
- Ölçüm: 26 imaj: 13 statik, 5 musl, 2 glibc, 6 yorumlanan (nanomq/grafana betik arkasında native) → 18/26 dönüşür; arm listesi okunabilen 19'un 16'sında armv7/v6 (x86 kapsayıcı)
- Karar: D-074 (`[env]` eklenecek; giriş betiği/tini atılır, User yok sayılır, port → net=open)
- Açık/sorun: Docker Hub anonim oran sınırı 7 imajın mimari listesini ve 3 çekmeyi engelledi (yeniden denendi); 1024 altı port isteyen imajlarda args değişmeli

### faz-4/07-docker-import — tamam (d9603ab)
- Ne var: crates/edgeslot-tool/src/import.rs (import, Options, ELF okuyucu, katman/whiteout, tini+giriş betiği takibi, musl kütüphane çözümü); oci.rs manifest_any/blob_to; manifest `[env]`, args'ta `${SLOT_DIR}`/`${ARCH}`; paket `data/arch/<arch>/`; scripts/import_compare.py
- Sonraki adımın kullanacağı: `edgeslot import <imaj|tar> -o x.slot --sign k [--arch --exec --arg --read --write]`; results/2026-12-04-x86-import-vs-docker.json
- Çalıştır: `python3 scripts/import_compare.py --out results/<ad>.json` (docker gerekir)
- Ölçüm (x86 kapsayıcı): başlama 11–13 ms / Docker 193–224 ms; servis+daemon 7,5+2,9 – 16,0+2,9 MB / servis+shim 7,4+11,0 – 13,7+10,9 MB (dockerd 127 + containerd 60 MB hariç); disk 15,7–20,5 / 38,2–41,7 MB. Kart: ölçülmedi
- Karar: D-075 (args genişletme), D-076 (katmanlar sistem tar'ı ile)
- Açık/sorun: glibc imajları reddediliyor; kopyalanan config imajın başka dosyalarını isteyebilir (mosquitto); 1024 altı port args değişikliği ister
