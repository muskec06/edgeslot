# Faz 4 devir notları (arşiv)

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
