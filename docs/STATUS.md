# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-10/06-faz10-kapisi
**Rapor sayacı:** 1/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-06-faz-10-ara-1.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM)

## Fazlar

| Faz | Ad | Adım | Durum |
| --- | --- | --- | --- |
| 0 | Çekirdek kanıtı | 7 | tamam |
| 1 | Gerçek kart, gerçek protokol | 11 | tamam (sanal; kart ölçülmedi) |
| 2 | Paket ve güncelleme | 7 | tamam (sanal; kart ölçülmedi) |
| 3 | Yayın | 6 | tamam (sanal; yayın yapılmadı, D-062) |
| 4 | Depo, sanal kart v2, Docker içe aktarma | 9 | tamam (sanal; kart ölçülmedi) |
| 5 | glibc/podman imajları, ajan belleği, gerçek init | 6 | tamam (sanal; kart ölçülmedi) |
| 6 | Fark güncellemesi, OCI ajanı, durum raporu, import eksikleri | 7 | tamam (sanal; kart ölçülmedi) |
| 7 | İmaj düzeni, düşük port, OCI farkı | 9 | tamam (sanal; kart ölçülmedi) |
| 8 | İmaj görünümü, import denemesi, pull farkı, ARM öykünmesi | 6 | tamam (sanal + ARM öykünme/VM; kart ölçülmedi) |
| 9 | Paket bağları, kök olmayan görünüm, yerel ARM ölçümü, config yardımı | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 10 | Başlatma sırası, compose, ayrı kullanıcı, veri bağlama | 6 | aktif (D-106) |

## Faz 10

**Başlatma sırası, compose içe aktarma, kök olmayan ayrı kullanıcı, veri bağlama (D-106). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-10/01-kapsam.md) | tamam | b64751c |
| [02-baslatma-sirasi](steps/faz-10/02-baslatma-sirasi.md) | tamam | db21fec |
| [03-compose-ice-aktarma](steps/faz-10/03-compose-ice-aktarma.md) | tamam | 019b302 |
| [04-kok-olmayan-kullanici](steps/faz-10/04-kok-olmayan-kullanici.md) | tamam | 863e35f |
| [05-veri-baglama](steps/faz-10/05-veri-baglama.md) | tamam | (bu commit) |
| [06-faz10-kapisi](steps/faz-10/06-faz10-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-10/03-compose-ice-aktarma — tamam (019b302)
- Ne var: edgeslot-tool yaml.rs (`parse`, compose alt kümesi → JSON), compose.rs (`read`, `services`, `import_all`, `Service`); `edgeslot import-compose <dosya> -o <klasör> --sign`; import `Options` env/volumes/ports/entrypoint/cmd; scripts/compose/edge-stack, scripts/compose_check.py
- Sonraki adımın kullanacağı: `compose::import_all(path, out, signer, &Options)`; `Options` Clone + Default
- Çalıştır: `sudo python3 scripts/compose_check.py --out results/<ad>.json` (root + ağ)
- Ölçüm (x86 konteyner): mosquitto + influxdb 1.8 + telegraf üçü çalışıyor, 0 yeniden başlatma; telegraf `mem` 2.5 s'de influx'ta, MQTT ile yayınlanan 21.5 influx'a ulaştı (results/2026-12-06-compose-edge-stack.json). Kart: ölçülmedi
- Karar: D-108
- Açık/sorun: servis adları ad çözmez (ortak host ağı) → not 127.0.0.1 der; bağlanan klasör taşınmaz (not)

### faz-10/04-kok-olmayan-kullanici — tamam (863e35f)
- Ne var: edgeslotd subids.rs (`find`, `assign`, `map_helper`, `enter`, `probe`, `usable`); supervisor.rs `Isolation.subids`, `Slot.subid`, `UserNs::{Own,Mapped}`, `Handover` (iş klasörü/work_dirs/boru ad alanında eklentiye); `features.subuid`; scripts/subuid_check.py
- Sonraki adımın kullanacağı: `Handover` (05'in bağlanan veri klasörleri de eklentiye devredilmeli), `mount_plan(slot, work, owner, subuid)`
- Çalıştır: `sudo python3 scripts/subuid_check.py --out results/<ad>.json` (geçici kullanıcı yaratıp siler)
- Ölçüm (x86 konteyner): 3 eklenti 3 ayrı uid, /dev/stdout yeniden açılıyor, work_dirs yeniden başlatmada korunuyor, Landlock /tmp'yi engelliyor, a'nın uid'i b'nin dosyasını okuyamıyor, [[mount]] yazılabilir, çalışma zamanı kullanıcısı durum klasörünü silebiliyor (results/2026-12-06-subuid-plugins.json). Kart: ölçülmedi
- Karar: D-109
- Açık/sorun: kök olmayan yolda /dev gizlenmiyor; testte ETXTBSY yarışı yeniden denemeyle giderildi; ara rapor docs/reports/2026-12-06-faz-10-ara-1.md

### faz-10/05-veri-baglama — tamam (bu commit)
- Ne var: import.rs `--mounts` iken volume/veri klasörü `[[mount]] work = "vol/<yol>"` (`volume_mount_ok`); `import --env AD=değer`; scripts/influx_check.py; postgres_check `paths_rewritten`, `data_mount`
- Sonraki adımın kullanacağı: `python3 scripts/influx_check.py`, `postgres_check.py --mounts` (kapı için)
- Çalıştır: `sudo python3 scripts/influx_check.py --out results/<ad>.json` (root + ağ)
- Ölçüm (x86 konteyner): postgres --mounts SQL 42, yazım yok; influxdb 2.7 --mounts yazım yok, setup+yazma+sorgu 21.5, yeniden başlatma sonrası veri duruyor; import_batch --mounts 20 imajda önceki sonuçla aynı (results/2026-12-06-*-mounts-data.json). Kart: ölçülmedi
- Karar: D-110
- Açık/sorun: `/data` gibi kendi üst klasörlü volume'lar hâlâ yeniden yazılıyor (bilerek)
