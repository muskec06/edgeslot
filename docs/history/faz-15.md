# Faz 15 — eski devir notları

### faz-15/01-kapsam — tamam (c0388af)
- Ne var: D-127 (kapı: devam, kapsam taslaktaki gibi); Faz 14 tablosu ve notları docs/history/faz-14.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-15/02-container-aygit.md; import.rs `container_package` serial reddi, container-run `create`
- Karar: filo paneli, yayın, kart yine ertelendi (kullanıcı kararı)

### faz-15/02-container-aygit — tamam (dea54e9)
- Ne var: import.rs `container_package` `serial` reddi kalktı: `--device <konak>:<at>` + `[needs] serial` (at); container-run `--device` (HostConfig.Devices), özel /dev'de olmayan düğümü reddeder; scripts/container_device_check.py
- Sonraki adımın kullanacağı: `--device`; results/2026-12-07-container-device.json
- Çalıştır: `sudo python3 scripts/container_device_check.py --out results/<ad>.json` (podman API soketi)
- Ölçüm (x86 kapsayıcı, podman): node-red container'ında /dev/ttyACM0 = pty düğümü (88:0, dialout 660), 1880 1,0 s. pty başka devpts'te yazılamıyor (EIO); veri yolu yerel serial_at_check ile sınandı. Kart/USB: ölçülmedi
- Karar: D-128
- Açık/sorun: gerçek USB adaptörle container'a veri yazımı denenmedi (kart yok)

### faz-15/03-motor-soket-grubu — tamam (705585e)
- Ne var: install.sh `--engine-group` (grup + podman.socket.d/edgeslot.conf, kaldırmada silinir); test_install_sh.sh engine_group_dropin/removed; scripts/engine_sock.py `group_socket()` (survey, binds, device betikleri 666 yerine); compose_survey.py run.json `detail`
- Sonraki adımın kullanacağı: `engine_sock.group_socket`; README/DOCKER.md `--engine-group`
- Çalıştır: `sh scripts/test_install_sh.sh <dist>` (check.sh içinde)
- Ölçüm (x86 kapsayıcı, podman, soket root:edgeslot-engine 0660): survey 6 aktarıldı 5 çalışıyor (grafana, node-red podman); zigbee2mqtt artık paketleniyor, adaptör yok: "cannot start: /dev/ttyUSB0: No such file" (detail); binds "seeded" 3,0/2,0 s. Kart: ölçülmedi
- Karar: D-129


## Faz 15

**Container yolunda seri aygıt, motor soketi grubu, önbellek budama, ARM ölçümü (D-127). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-15/01-kapsam.md) | tamam | (c0388af) |
| [02-container-aygit](steps/faz-15/02-container-aygit.md) | tamam | (dea54e9) |
| [03-motor-soket-grubu](steps/faz-15/03-motor-soket-grubu.md) | tamam | (705585e) |
| [04-onbellek-budama](steps/faz-15/04-onbellek-budama.md) | tamam | (ba09b5d) |
| [05-arm-yerel-faz15](steps/faz-15/05-arm-yerel-faz15.md) | tamam | (dda0fe2) |
| [06-faz15-kapisi](steps/faz-15/06-faz15-kapisi.md) | tamam | (bu commit) |

### faz-15/04-onbellek-budama — tamam (ba09b5d)
- Ne var: import.rs `prune_cache(dir, max_bytes, older_than)` (mtime'a göre en eski önce), `cache_hit` mtime yeniler, `auto_prune` (`EDGESLOT_BLOB_CACHE_MAX_MB`); main.rs `cache prune` + `age()`; tests/oci.rs budama bölümü
- Sonraki adımın kullanacağı: `edgeslot cache prune --dir <önbellek> --max-mb N`
- Çalıştır: `cargo test -p edgeslot-tool --test oci image_pulls`
- Ölçüm: yok (işlevsel test; x86)
- Karar: D-130
- Ara rapor: docs/reports/2026-12-07-faz-15-ara-1.md

### faz-15/05-arm-yerel-faz15 — tamam (dda0fe2)
- Ne var: arm-native.yml "Faz 15 checks" (container_device_check, engine_group_check, cache prune); scripts/engine_group_check.py (gerçek systemd'de install.sh drop-in'i, soketi bağlayarak ping); devices.rs testi son satırı bekliyor (yarış giderildi)
- Sonraki adımın kullanacağı: results/2026-12-08-{container-device,engine-group}-aarch64-native.json, cache-prune-aarch64-native.txt
- Çalıştır: `sudo python3 scripts/engine_group_check.py --out results/<ad>.json` (systemd + podman.socket)
- Ölçüm (aarch64 bulut VM): container'da /dev/ttyACM0 88:0, node-red 1880 1,0 s; podman.socket root:edgeslot-engine 0660, /run/podman 0700; grup üyesi bağdan 200, grupsuz reddedildi; budama 3 MB'lık eski girdiyi sildi. Kart: ölçülmedi
- Açık/sorun: oturum diski testlerin /tmp'de bıraktığı ~23 bin klasörle doldu (elle temizlendi); testlerin geçici klasör temizliği ayrı ele alınmalı

### faz-15/06-faz15-kapisi — tamam (454a796)
- Ne var: scripts/gate_faz15.py (device, binds, serial, units, install, profile, arm) 7/7; results/2026-12-08-gate-faz15.json; docs/steps/faz-16/01..06 taslağı; faz raporu
- Sonraki adımın kullanacağı: kapı kararı "Devam (taslak)" (2026-12-08) → faz-16/01 DECISIONS'a D-131 olarak yazar
- Çalıştır: `sudo python3 scripts/gate_faz15.py --out results/<tarih>-gate-faz15.json` (podman)
- Ölçüm (x86 kapsayıcı): container'da /dev/ttyACM0 88:0, node-red 1880 15,0 s (imaj çekme dahil); binds 3,1/3,0 s. ARM: VM sonuçları. Kart: ölçülmedi

