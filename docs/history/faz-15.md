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

