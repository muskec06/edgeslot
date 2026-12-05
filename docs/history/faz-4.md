# Faz 4 devir notları (arşiv)

## Faz 4 tablosu (kapandı 2026-12-05)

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
| [08-faz4-kapisi](steps/faz-4/08-faz4-kapisi.md) | tamam | 1b7d07e |

### faz-4/01-kapsam — tamam (53bc021)
- Ne var: Faz 4 yeniden tanımlandı (D-065..D-068): sanal kart v2, paket deposu, OCI, çekmeyle güncelleme, Docker araştırma + import, kapı; adım dosyaları docs/steps/faz-4/; eski filo taslağı docs/history/faz-4-filo-taslak/
- Sonraki adımın kullanacağı: vm_run.sh (qemu UART → pty; Debian linux-image .deb'den i2c-stub/gpio-mockup)
- Karar: x86_64 ana platform (KVM yok, VM'siz); ağ işleri ayrı `edgeslot` aracında; Docker dönüşümü statik + musl-dinamik
- Açık/sorun: Debian 5.10 armmp çekirdeğinde gpio-mockup/i2c-stub modülü olup olmadığı 02'de doğrulanacak

### faz-4/02-sanal-kart-v2 — tamam (02c9eff)
- Ne var: scripts/vm_devices.sh (Debian 5.10 çekirdek paketi; virt: PCI 16550 + PL061; vexpress-a15: ikinci PL011 + i2c-versatile/i2c-dev; ana makine pty'sinde modbus-sim rtu), crates/edgeslot-bench/src/bin/devcheck.rs (gpio / i2c [nack] / stats)
- Sonraki adımın kullanacağı: devcheck eklentisi; VM'de modül yükleme (kmod insmod initrd'den)
- Çalıştır: `bash scripts/vm_devices.sh armv7 --out f.json` (~3 dk; aarch64 ~2 dk)
- Ölçüm: armv7 2 makine + aarch64 1 makine, 7/7 denetim geçti (results/2026-12-04-qemu-system-*-vm-devices.json; emülasyon). Kart: ölçülmedi
- Karar: i2c-stub/gpio-mockup Debian çekirdeğinde yok → qemu'nun gerçek denetleyicileri (PL061, Versatile I2C + SiI9022, 16550/PL011) kullanıldı; check'e girmez, kapıda koşar
- Açık/sorun: Landlock 5.10'da yok (uyarı); vexpress'te GPIO denetlenmedi (serbest denetleyici yok)

### faz-4/03-paket-deposu — tamam (75ae908)
- Ne var: crates/edgeslot-tool (`edgeslot` ikilisi): index.rs (Index, Entry, resolve, version_cmp), http.rs (std HTTP/1.1 GET: aralık, chunked, yönlendirme), fetch.rs (Source http/klasör, read_index + seri denetimi, fetch: önbellek/sürdürme/doğrulama), repo.rs (add, promote); sign.rs: `Signer::sign_index`, `verify_index` (ayrı alan); docs/REPO.md (doc-check'li)
- Sonraki adımın kullanacağı: `fetch::Source`, `fetch::read_index`, `fetch::fetch`, `repo::add/promote`; OCI aynı Entry/doğrulama zincirine bağlanmalı
- Çalıştır: `cargo test -p edgeslot-tool` (14 test: HTTP üzerinden kurulum/yükseltme, kesilen indirmenin sürdürülmesi, değiştirilmiş paket, sahte/eski dizin, değişmez sürüm, güvenilmeyen paket anahtarı, kanallar, CLI)
- Karar: D-069 (yalnız http:// + klasör), D-070 (metin dizin + seri + ayrı imza alanı)
- Açık/sorun: `edgeslot` ikilisi henüz release.sh/install.sh'e girmedi (05'te ajanla birlikte); https yok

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

### faz-4/08-faz4-kapisi — tamam (1b7d07e)
- Ne var: scripts/gate_faz4.py (zincir: import → OCI registry:2 → pull --install → çalışır; repo + ajan → çalışır; fleet_sim 20+armv7 VM, 3+aarch64 VM; vm_devices armv7/aarch64); docs/steps/faz-5/ taslağı; faz raporu
- Sonraki adımın kullanacağı: docs/steps/faz-5/01-kapsam.md (kullanıcı kararıyla güncellenir)
- Çalıştır: `python3 scripts/gate_faz4.py --out results/<ad>.json` (~40 dk; `--skip-vm` ~2 dk)
- Ölçüm: 5/5 koşu geçti; daemon boşta x86 2,9 MB, armv7 VM 964 KB, aarch64 VM 936 KB; ajan 3,8 MB / 988 / 1004 KB (results/2026-12-05-gate-faz4.json). Kart: ölçülmedi
- Açık/sorun: aarch64 VM'de ağ yoktu (arm64 çekirdeğinde virtio/virtio_ring modül); vm_fleet.sh mevcut modülleri yükler
