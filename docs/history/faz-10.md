# Faz 10 — eski devir notları

### faz-10/01-kapsam — tamam (b64751c)
- Ne var: D-106 (kapı: devam, kapsam taslaktaki gibi); Faz 9 tablosu ve eski notlar docs/history/faz-9.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-10/02-baslatma-sirasi.md; manifest.rs `validate_set`, supervisor.rs `start_all`/`tick`
- Karar: filo paneli, yayın, kart yine ertelendi (kullanıcı kararı)

### faz-10/02-baslatma-sirasi — tamam (db21fec)
- Ne var: manifest.rs `after`, `ready_port`, `after_cycle` (validate_set); supervisor.rs `State::Waiting`, `start`, `deps_ready`, `slot_ready`; import `--after`, ilk TCP portu `ready_port`; `--init` busybox uygulama adı düzeltmesi; scripts/after_check.py
- Sonraki adımın kullanacağı: `import::Options.after`, manifest `after`/`ready_port` (compose `depends_on` → `after`)
- Çalıştır: `python3 scripts/after_check.py --out results/<ad>.json` (root + ağ)
- Ölçüm (x86 konteyner): mosquitto ilk açılışta 2 s hazırlanırken telegraf `after` olmadan 4 yeniden başlatma, `after` ile 0 (3+3 tur; results/2026-12-06-after-mosquitto-telegraf.json). Kart: ölçülmedi
- Karar: D-107
- Açık/sorun: `--init` busybox bağlarında 127 ile düşüyordu (önceden var olan hata, düzeltildi)

### faz-10/03-compose-ice-aktarma — tamam (019b302)
- Ne var: edgeslot-tool yaml.rs (`parse`, compose alt kümesi → JSON), compose.rs (`read`, `services`, `import_all`, `Service`); `edgeslot import-compose <dosya> -o <klasör> --sign`; import `Options` env/volumes/ports/entrypoint/cmd; scripts/compose/edge-stack, scripts/compose_check.py
- Sonraki adımın kullanacağı: `compose::import_all(path, out, signer, &Options)`; `Options` Clone + Default
- Çalıştır: `sudo python3 scripts/compose_check.py --out results/<ad>.json` (root + ağ)
- Ölçüm (x86 konteyner): mosquitto + influxdb 1.8 + telegraf üçü çalışıyor, 0 yeniden başlatma; telegraf `mem` 2.5 s'de influx'ta, MQTT ile yayınlanan 21.5 influx'a ulaştı (results/2026-12-06-compose-edge-stack.json). Kart: ölçülmedi
- Karar: D-108
- Açık/sorun: servis adları ad çözmez (ortak host ağı) → not 127.0.0.1 der; bağlanan klasör taşınmaz (not)

## Faz 10 tablosu

**Başlatma sırası, compose içe aktarma, kök olmayan ayrı kullanıcı, veri bağlama (D-106). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-10/01-kapsam.md) | tamam | b64751c |
| [02-baslatma-sirasi](steps/faz-10/02-baslatma-sirasi.md) | tamam | db21fec |
| [03-compose-ice-aktarma](steps/faz-10/03-compose-ice-aktarma.md) | tamam | 019b302 |
| [04-kok-olmayan-kullanici](steps/faz-10/04-kok-olmayan-kullanici.md) | tamam | 863e35f |
| [05-veri-baglama](steps/faz-10/05-veri-baglama.md) | tamam | b15a5ce |
| [06-faz10-kapisi](steps/faz-10/06-faz10-kapisi.md) | tamam | 3a44a4c |

### faz-10/04-kok-olmayan-kullanici — tamam (863e35f)
- Ne var: edgeslotd subids.rs (`find`, `assign`, `map_helper`, `enter`, `probe`, `usable`); supervisor.rs `Isolation.subids`, `Slot.subid`, `UserNs::{Own,Mapped}`, `Handover` (iş klasörü/work_dirs/boru ad alanında eklentiye); `features.subuid`; scripts/subuid_check.py
- Sonraki adımın kullanacağı: `Handover` (05'in bağlanan veri klasörleri de eklentiye devredilmeli), `mount_plan(slot, work, owner, subuid)`
- Çalıştır: `sudo python3 scripts/subuid_check.py --out results/<ad>.json` (geçici kullanıcı yaratıp siler)
- Ölçüm (x86 konteyner): 3 eklenti 3 ayrı uid, /dev/stdout yeniden açılıyor, work_dirs yeniden başlatmada korunuyor, Landlock /tmp'yi engelliyor, a'nın uid'i b'nin dosyasını okuyamıyor, [[mount]] yazılabilir, çalışma zamanı kullanıcısı durum klasörünü silebiliyor (results/2026-12-06-subuid-plugins.json). Kart: ölçülmedi
- Karar: D-109
- Açık/sorun: kök olmayan yolda /dev gizlenmiyor; testte ETXTBSY yarışı yeniden denemeyle giderildi; ara rapor docs/reports/2026-12-06-faz-10-ara-1.md

### faz-10/05-veri-baglama — tamam (b15a5ce)
- Ne var: import.rs `--mounts` iken volume/veri klasörü `[[mount]] work = "vol/<yol>"` (`volume_mount_ok`); `import --env AD=değer`; scripts/influx_check.py; postgres_check `paths_rewritten`, `data_mount`
- Sonraki adımın kullanacağı: `python3 scripts/influx_check.py`, `postgres_check.py --mounts` (kapı için)
- Çalıştır: `sudo python3 scripts/influx_check.py --out results/<ad>.json` (root + ağ)
- Ölçüm (x86 konteyner): postgres --mounts SQL 42, yazım yok; influxdb 2.7 --mounts yazım yok, setup+yazma+sorgu 21.5, yeniden başlatma sonrası veri duruyor; import_batch --mounts 20 imajda önceki sonuçla aynı (results/2026-12-06-*-mounts-data.json). Kart: ölçülmedi
- Karar: D-110
- Açık/sorun: `/data` gibi kendi üst klasörlü volume'lar hâlâ yeniden yazılıyor (bilerek)

### faz-10/06-faz10-kapisi — tamam (3a44a4c)
- Ne var: scripts/gate_faz10.py (after, compose, subuid, influx, pgmounts, links, nonroot); faz raporu docs/reports/2026-12-06-faz-10-faz-sonu.md; docs/steps/faz-11/ taslağı; Faz 10 tablosu docs/history/faz-10.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-11/01-kapsam.md (kullanıcı kararıyla güncellenir)
- Çalıştır: `sudo python3 scripts/gate_faz10.py --out results/<ad>.json` (~4 dk; root + docker + ağ)
- Ölçüm: 7/7 geçti (results/2026-12-06-gate-faz10.json). Kart: ölçülmedi
- Açık/sorun: kapı kararı: Devam (D-111); dockerd konteynerde boşta kapanıyor, kapıdan önce başlatılmalı
