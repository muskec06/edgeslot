# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-30/02-toplu-etiket
**Rapor sayacı:** 1/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-12-faz-29-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM), Faz 12 (2026-12-07, x86 + aarch64 bulut VM), Faz 13 (2026-12-07, x86 + aarch64 bulut VM), Faz 14 (2026-12-07, x86 + aarch64 bulut VM), Faz 15 (2026-12-08, x86 + aarch64 bulut VM), Faz 16 (2026-12-08, x86 + aarch64 bulut VM), Faz 17 (2026-12-08, x86 + aarch64 bulut VM), Faz 18 (2026-12-08, x86), Faz 19 (2026-12-08, x86), Faz 20 (2026-12-09, x86), Faz 21 (2026-12-09, x86), Faz 22 (2026-12-10, x86), Faz 23 (2026-12-10, x86), Faz 24 (2026-12-10, x86), Faz 25 (2026-12-11, x86), Faz 26 (2026-12-11, x86), Faz 27 (2026-12-12, x86), Faz 28 (2026-12-12, x86), Faz 29 (2026-12-12, x86)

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
| 12 | Hazır işareti, AppArmor profili, gerçek compose, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 13 | Compose podman yolu, giriş betiği kurulumu, devices, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 14 | Container soket izni, bağlı dosyalar, imaj çekme sınırı, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 15 | Container yolunda aygıt, motor soketi grubu, önbellek budama, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 16 | Geçici klasörler, compose env_file/user, bellek sınırı, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 17 | Compose değişkenleri, secrets/configs, yerel sınır cgroup v2, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 18 | Filo sunucusu, cihaz kaydı, web paneli | 6 | tamam (x86; kart ölçülmedi) |
| 19 | OTA ve uzaktan yapılandırma | 7 | tamam (x86; kart ölçülmedi) |
| 20 | Ürünleşme: roller, uyarılar, günlük, kurulum, demo | 6 | tamam (x86; kart ölçülmedi) |
| 21 | Operasyon derinliği ve ölçek | 6 | tamam (x86; kart ölçülmedi) |
| 22 | Anlık kanal ve büyük filo | 8 | tamam (x86; kart ölçülmedi) |
| 23 | Çalışma zamanı OTA, iki aşamalı giriş, gözlem | 6 | tamam (x86; kart ölçülmedi) |
| 24 | Sahada işletme: yayın zaman aşımı, TOTP QR, geçmiş maliyeti, bakım penceresi | 5 | tamam (x86; kart ölçülmedi) |
| 25 | Uç güvenlik denetimi 2, webhook DNS, yük altında geçmiş, pencere görünürlüğü | 5 | tamam (x86; kart ölçülmedi) |
| 26 | Kurumsal güven: gecikme kaynağı, kurulumda sunucu anahtarı, iki kişi onayı, zincirli denetim kaydı | 5 | tamam (x86; kart ölçülmedi) |
| 27 | Güvenin kalıntıları: kısa kilit, test klasörleri, onay kapsamı, zincir sabitleme | 5 | tamam (x86; kart ölçülmedi) |
| 28 | Ölçek ve onay akışı: akışla anlık görüntü, onaylı toplu eylem, onay bildirimi, denetim görünürlüğü | 5 | tamam (x86; kart ölçülmedi) |
| 29 | Kurumsal işletme: akışla yedek, kilit kök nedeni, etiket kapsamlı roller, denetim raporu | 6 | tamam (x86; kart ölçülmedi) |
| 30 | Kurumsal kimlik ve saha yönetimi: kapsamlı geçmiş, toplu etiket, anahtar süresi, OIDC, yedek kalıntıları | 6 | aktif (kapı: devam, D-198) |

## Faz 30

**Kurumsal kimlik ve saha yönetimi: kapsamlı hesaba filo geçmişi, toplu etiket atama, API anahtarı süresi ve döndürme, OIDC ile panel girişi, yedeğin kalıntıları (kapı kararı: devam, D-198). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsamli-gecmis](steps/faz-30/01-kapsamli-gecmis.md) | tamam | (bu commit) |
| [02-toplu-etiket](steps/faz-30/02-toplu-etiket.md) | bekliyor |  |
| [03-anahtar-suresi](steps/faz-30/03-anahtar-suresi.md) | bekliyor |  |
| [04-oidc-giris](steps/faz-30/04-oidc-giris.md) | bekliyor |  |
| [05-yedek-kalintilari](steps/faz-30/05-yedek-kalintilari.md) | bekliyor |  |
| [06-faz30-kapisi](steps/faz-30/06-faz30-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-29/04-denetim-raporu — tamam (7a1c5a3)
- Ne var: fleet report.rs (`pairs`, `summary`, `csv`, `App::audit_report`); `GET /api/v1/audit/report?from=&to=&format=csv` (admin); panel Activity → "Audit report"
- Sonraki adımın kullanacağı: rapor JSON `summary`, `head.export` (`verify-events --anchor` ile), scripts/history_load.py, tests/fleet.rs
- Çalıştır: `cargo test -p edgeslot-fleet --lib report::`
- Ölçüm: yok (gerçek HTTP, demo 6, x86: 2 öneri → 1 onay 2 s, 1 ret; baş sonraki dışa aktarımda bulundu; `results/2026-12-12-audit-report.json`)
- Karar: D-197
- Açık: yapılandırmada `config.rollback` önerisi de çift sayılır (doğru); rapor tüm kaydı okur (dışa aktarım gibi, en çok 40 MiB)

### faz-29/05-faz29-kapisi — tamam (635ff4a)
- Ne var: scripts/gate_faz29.py (`check_backup`, `check_lock`, `check_scoped`, `check_report` + önceki kapıların kontrolleri, `--only`); Faz 30 adım dosyaları
- Sonraki adımın kullanacağı: devices.rs `GET history` ve örnekleme, scope.rs `scope_gate`, web/app.js Overview `#hist`
- Çalıştır: `python3 scripts/gate_faz29.py --quick`
- Ölçüm (x86, 10k+10k): yedek sırasında RSS +16 MB (567 / 550 MB), p99 1,9 ms, en uzun 114 ms; kilit testi 40/40; birim 93 / 112 / 90; musl 2,64 MB, panel 217 KB (`results/2026-12-12-gate-faz29.json`)
- Karar: D-198 (kapı geçti, devam)
- Açık: kart ölçülmedi (D-049)

### faz-30/01-kapsamli-gecmis — tamam (bu commit)
- Ne var: store.rs `Sample.groups`/`GroupCount`; devices.rs `group_counts`, `shared`, `GROUPS`, `history_in` (`?group=`); `App.history_by`, `serve --history-by`; history.rs biçim 2; scope.rs `/history` kolu; panel `ownHistory()`; examples/history_groups.rs
- Sonraki adımın kullanacağı: scope.rs `POST devices/bulk` kolu (`new_work`), devices.rs `labels`, `valid_label`
- Çalıştır: `cargo run -p edgeslot-fleet --release --example history_groups`
- Ölçüm (x86, 10k cihaz, 64 site, 2880 örnek): örnek başına 0,28 ms; bellek +6 MB; history.bin +3,9 MB (`results/2026-12-12-history-groups.json`)
- Karar: D-199
- Açık: biçim 2'yi eski sunucu okuyamaz (geri dönüşte geçmiş kenara bırakılır)
