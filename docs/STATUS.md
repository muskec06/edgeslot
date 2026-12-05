# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-6/02-delta-guncelleme
**Rapor sayacı:** 1/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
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
| [02-delta-guncelleme](steps/faz-6/02-delta-guncelleme.md) | bekliyor |  |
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

### faz-5/05-init-dogrulama — tamam (51f2180)
- Ne var: scripts/vm_init.py (`--distro debian|alpine`): iki açılışlı VM; misafir betiği install.sh `--repo` → yeniden başlatma → servisler, güncelleme, SIGKILL sonrası yeniden başlatma, `--uninstall --purge`
- Sonraki adımın kullanacağı: `python3 scripts/vm_init.py --distro <d> --out <json>` (kapı ikisini de koşar)
- Çalıştır: `python3 scripts/vm_init.py --distro alpine` (~3 dk; ilk koşu kök dosya sistemini kurar)
- Ölçüm (qemu-system-x86_64 TCG, emülasyon): Debian/systemd 8/8, Alpine/OpenRC 8/8; kurulum 10,1 / 3,7 s, yayından sonra güncelleme 1,2 / 2,2 s, init'in yeniden başlatması 7,9 / 3,5 s; edgeslotd 964 / 988 KB, ajan 1000 / 936 KB (results/2026-12-05-vm-init-*.json). Kart: ölçülmedi
- Karar: D-083 (x86_64 VM'de, ARM'da değil)
- Açık/sorun: `apk --allow-untrusted` yolu otomatik onayda reddedildi; resmi minirootfs + imzalı apk kullanıldı; qemu-system-x86 ve debootstrap apt ile kuruldu (setup betiğinde yok)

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
