# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-12/03-apparmor-profili
**Rapor sayacı:** 2/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-06-faz-11-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM)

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
| 11 | Compose adları, kök olmayan /dev, giriş betiği env, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 12 | Hazır işareti, AppArmor profili, gerçek compose, ARM ölçümü | 6 | aktif (D-115) |

## Faz 12

**Hazır işareti, AppArmor profili, gerçek compose dosyaları, ARM ölçümü (D-115). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-12/01-kapsam.md) | tamam | e7ba71f |
| [02-hazir-isareti](steps/faz-12/02-hazir-isareti.md) | tamam | (bu commit) |
| [03-apparmor-profili](steps/faz-12/03-apparmor-profili.md) | bekliyor |  |
| [04-gercek-compose](steps/faz-12/04-gercek-compose.md) | bekliyor |  |
| [05-arm-yerel-faz11](steps/faz-12/05-arm-yerel-faz11.md) | bekliyor |  |
| [06-faz12-kapisi](steps/faz-12/06-faz12-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-11/06-faz11-kapisi — tamam (61b4b04)
- Ne var: scripts/gate_faz11.py (compose, subuid, try, arm [results/'tan], influx, pgmounts, nonroot); faz raporu docs/reports/2026-12-06-faz-11-faz-sonu.md; docs/steps/faz-12/ taslağı; Faz 11 tablosu docs/history/faz-11.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-12/01-kapsam.md (kullanıcı kararıyla güncellenir)
- Çalıştır: `sudo python3 scripts/gate_faz11.py --out results/<ad>.json` (~7 dk; root + docker + ağ)
- Ölçüm: 7/7 geçti (results/2026-12-06-gate-faz11.json). Kart: ölçülmedi
- Açık/sorun: kapı kararı: Devam (D-115); dockerd konteynerde boşta kapanıyor, kapıdan önce başlatılmalı

### faz-12/01-kapsam — tamam (e7ba71f)
- Ne var: D-115 (kapı: devam, kapsam taslaktaki gibi); Faz 11 tablosu ve eski notlar docs/history/faz-11.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-12/02-hazir-isareti.md; supervisor.rs `deps_ready`/`slot_ready`, import.rs `ready_port`
- Karar: filo paneli, yayın, kart yine ertelendi (kullanıcı kararı)

### faz-12/02-hazir-isareti — tamam (bu commit)
- Ne var: manifest `after_timeout` (varsayılan 60 s, 0 = sonsuz); supervisor.rs `Slot.waiting_since`, `after_timeout()`, süre dolunca uyarı + başlat; run dosyası "waiting for X (N s of T s)" (5 s'de bir); import `--ready-port <port>|none`; compose ready_port yalnız healthcheck/yayımlanan port; `--try` port açılmazsa `--ready-port` önerir
- Sonraki adımın kullanacağı: `Manifest.after_timeout`, `AFTER_TIMEOUT_DEFAULT`
- Çalıştır: `sudo python3 scripts/after_timeout_check.py --out results/<ad>.json` (~70 s; root + ağ)
- Ölçüm (x86 konteyner): ready_port 8094 açılmayan telegraf'a bağlı mosquitto 60,06 s'de başladı (uyarıyla); `--ready-port none` ile 0,05 s. Kart: ölçülmedi
- Karar: D-116
