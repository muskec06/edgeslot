# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** Faz 5 kapı kararı (kullanıcı: devam / yön değiştir / dur), sonra faz-6/01-kapsam
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-05-faz-5-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım)

## Fazlar

| Faz | Ad | Adım | Durum |
| --- | --- | --- | --- |
| 0 | Çekirdek kanıtı | 7 | tamam |
| 1 | Gerçek kart, gerçek protokol | 11 | tamam (sanal; kart ölçülmedi) |
| 2 | Paket ve güncelleme | 7 | tamam (sanal; kart ölçülmedi) |
| 3 | Yayın | 6 | tamam (sanal; yayın yapılmadı, D-062) |
| 4 | Depo, sanal kart v2, Docker içe aktarma | 9 | tamam (sanal; kart ölçülmedi) |
| 5 | glibc/podman imajları, ajan belleği, gerçek init | 6 | tamam (sanal; kart ölçülmedi) — kapı kararı bekleniyor |
| 6 | Fark güncellemesi, OCI ajanı, durum raporu, import eksikleri (taslak) | 6 | taslak (kapı kararına bağlı) |

## Faz 5

**glibc/podman imajları, ajan belleği, gerçek init (D-077, D-078). Ana platform x86_64, ARM VM'leri kapıda (D-066). Kart yok (D-049).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-5/01-kapsam.md) | tamam | bf62a22 |
| [02-glibc-import](steps/faz-5/02-glibc-import.md) | tamam | cf618ee |
| [03-podman-eklenti](steps/faz-5/03-podman-eklenti.md) | tamam | 6d5fd81 |
| [04-ajan-bellek](steps/faz-5/04-ajan-bellek.md) | tamam | 623d8c9 |
| [05-init-dogrulama](steps/faz-5/05-init-dogrulama.md) | tamam | 51f2180 |
| [06-faz5-kapisi](steps/faz-5/06-faz5-kapisi.md) | tamam | e8d394a |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-5/04-ajan-bellek — tamam (623d8c9)
- Ne var: package.rs `read_all` akışlı (`MemberReader`: okurken SHA-256, üye bellekte tutulmaz; SUMS/SIGNATURE ≤1 MiB); scripts/agent_memory.py; check.sh araç + container-run'ı her hedefe derler, boyutları basar
- Sonraki adımın kullanacağı: install.sh `--repo` ile ajan servisi (05 gerçek init altında dener)
- Çalıştır: `python3 scripts/agent_memory.py --out results/<ad>.json`
- Ölçüm (x86 kapsayıcı, 64 MB üyeli paket kurulduktan sonra): ajan tepe 69,3 MB → 3,0 MB (glibc), 66,6 MB → 1,1 MB (musl); boşta ajan 3,0 / edgeslotd 3,1 MB (glibc), 1,15 / 1,05 MB (musl); aarch64 boyut: edgeslotd 934 KB, edgeslot 1022 KB, container-run 433 KB (results/2026-12-05-x86-agent-memory.json). Kart: ölçülmedi
- Karar: D-082 (akışlı okuma; ajan bütçesi)
- Açık/sorun: Faz 4'teki "ajan 3,8 MB" glibc'nin kurulumdan sonra tuttuğu yığındı; musl'da fark yalnız kod sayfaları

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
