# Faz 5 devir notları (arşiv)

## Faz 5 tablosu (kapandı 2026-12-05)

**glibc/podman imajları, ajan belleği, gerçek init (D-077, D-078). Ana platform x86_64, ARM VM'leri kapıda (D-066). Kart yok (D-049).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-5/01-kapsam.md) | tamam | bf62a22 |
| [02-glibc-import](steps/faz-5/02-glibc-import.md) | tamam | cf618ee |
| [03-podman-eklenti](steps/faz-5/03-podman-eklenti.md) | tamam | 6d5fd81 |
| [04-ajan-bellek](steps/faz-5/04-ajan-bellek.md) | tamam | 623d8c9 |
| [05-init-dogrulama](steps/faz-5/05-init-dogrulama.md) | tamam | 51f2180 |
| [06-faz5-kapisi](steps/faz-5/06-faz5-kapisi.md) | tamam | e8d394a |

### faz-5/01-kapsam — tamam (bf62a22)
- Ne var: D-077 (kapı: devam), D-078 (Faz 5 kapsamı); docs/steps/faz-5/ 02–06; Faz 4 tablosu docs/history/faz-4.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-5/02-glibc-import.md; import.rs `musl_libs`, `Kind::Glibc`
- Karar: filo paneli yine ertelendi (ürün kararı kullanıcıda)

### faz-5/02-glibc-import — tamam (cf618ee)
- Ne var: import.rs glibc yolu (`needed_libs`, `glibc_has_argv0`, exec `ld-linux`), multiarch kütüphane klasörleri, `--net`, sürüm etiketten değilse tag'den (`default_version`); paket sınırı üye 256 MiB / toplam 1 GiB (D-079); import_compare.py `--only`, fluent-bit + promtail
- Sonraki adımın kullanacağı: `edgeslot import ... --net open`; yorumlanan imajda hata mesajı D-080'i adlandırır (03 burada `--podman` ekler)
- Çalıştır: `python3 scripts/import_compare.py --only fluent-bit,promtail` (docker gerekir)
- Ölçüm (x86 kapsayıcı): fluent-bit başlama 22 / Docker 329 ms, disk 70,3 / 131,6 MB; promtail 53 / 477 ms, 111,8 / 276,5 MB, bellek 113 / 74 MB (edgeslotd altında makinenin /var/log'unu tarıyor, Landlock yok) (results/2026-12-05-x86-import-vs-docker.json). Kart: ölçülmedi
- Karar: D-079 (paket sınırları), D-080 (glibc ≥2.33 dönüşür; D-068'in yerine)
- Açık/sorun: promtail 3.0.0 glibc <2.33 → reddedildi; çalışma anında dlopen edilen kütüphaneler (NSS) taranmıyor; env içindeki imaj yolları (SSL_CERT_FILE) taşınmıyor

### faz-5/03-podman-eklenti — tamam (6d5fd81)
- Ne var: plugins/container-run (Docker uyumlu API istemcisi, std + signal-hook: chunked okuma, çoklanmış log aktarımı, wait/stop/delete, eski konteyneri değiştirir); `edgeslot import --container BIN [--engine-socket P]`; release.sh `container-run-<sürüm>-<arch>`; scripts/container_plugin.py
- Sonraki adımın kullanacağı: `container-run --image REF [--socket] [--name] [--env] [--network] [--pull] [-- cmd]`
- Çalıştır: `python3 scripts/container_plugin.py --out results/<ad>.json` (podman servisi gerekir)
- Ölçüm (x86 kapsayıcı, podman 4.9.3): node-red 1,1 s'de 1880'de; `podman kill` sonrası yalnız node-red yeniden başladı (nats pid aynı), 1,5 s; durdurunca konteyner silindi; container-run 2,3 MB + edgeslotd 3,0 MB, conmon 2,4 MB, podman servisi 59 MB, konteyner 60 MB (results/2026-12-05-x86-container-plugin.json). Kart: ölçülmedi
- Karar: D-081
- Açık/sorun: soket erişimi = motor erişimi (testte chmod 666; cihazda grup); konteyner host ağında; podman bulut kapsayıcısına apt ile kuruldu (check'te yok, testler sahte motorla)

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
