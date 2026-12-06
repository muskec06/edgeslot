# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-11/01-kapsam (kapı kararıyla)
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-06-faz-10-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86)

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
| 10 | Başlatma sırası, compose, ayrı kullanıcı, veri bağlama | 6 | tamam (x86; kart ölçülmedi) |
| 11 | Compose adları, kök olmayan /dev, giriş betiği env, ARM ölçümü | 6 | taslak (kapı kararı bekleniyor) |

## Faz 11

**Taslak (kapı kararı bekleniyor): compose servis adları, kök olmayan /dev, giriş betiği env, ARM ölçümü. Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-11/01-kapsam.md) | bekliyor |  |
| [02-compose-ad-cozme](steps/faz-11/02-compose-ad-cozme.md) | bekliyor |  |
| [03-kok-olmayan-dev](steps/faz-11/03-kok-olmayan-dev.md) | bekliyor |  |
| [04-giris-betigi-env](steps/faz-11/04-giris-betigi-env.md) | bekliyor |  |
| [05-arm-yerel-faz10](steps/faz-11/05-arm-yerel-faz10.md) | bekliyor |  |
| [06-faz11-kapisi](steps/faz-11/06-faz11-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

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

### faz-10/06-faz10-kapisi — tamam (bu commit)
- Ne var: scripts/gate_faz10.py (after, compose, subuid, influx, pgmounts, links, nonroot); faz raporu docs/reports/2026-12-06-faz-10-faz-sonu.md; docs/steps/faz-11/ taslağı; Faz 10 tablosu docs/history/faz-10.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-11/01-kapsam.md (kullanıcı kararıyla güncellenir)
- Çalıştır: `sudo python3 scripts/gate_faz10.py --out results/<ad>.json` (~4 dk; root + docker + ağ)
- Ölçüm: 7/7 geçti (results/2026-12-06-gate-faz10.json). Kart: ölçülmedi
- Açık/sorun: kapı kararı kullanıcıda; dockerd konteynerde boşta kapanıyor, kapıdan önce başlatılmalı
