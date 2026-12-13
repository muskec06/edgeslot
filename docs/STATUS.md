# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-30/06-faz30-kapisi
**Rapor sayacı:** 2/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-13-faz-30-ara.md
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
| 30 | Kurumsal kimlik ve saha yönetimi: kapsamlı geçmiş, toplu etiket, anahtar süresi, OIDC, yedek kalıntıları | 7 | aktif (kapı: devam, D-198) |

## Faz 30

**Kurumsal kimlik ve saha yönetimi: kapsamlı hesaba filo geçmişi, toplu etiket atama, API anahtarı süresi ve döndürme, OIDC ile panel girişi, yedeğin kalıntıları (kapı kararı: devam, D-198). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsamli-gecmis](steps/faz-30/01-kapsamli-gecmis.md) | tamam | (30438e6) |
| [02-toplu-etiket](steps/faz-30/02-toplu-etiket.md) | tamam | (b1c56e7) |
| [03-anahtar-suresi](steps/faz-30/03-anahtar-suresi.md) | tamam | (8d842b8) |
| [04a-oidc-sunucu](steps/faz-30/04a-oidc-sunucu.md) | tamam | (1b9bff5) |
| [04b-oidc-panel](steps/faz-30/04b-oidc-panel.md) | tamam | (08b630a) |
| [05-yedek-kalintilari](steps/faz-30/05-yedek-kalintilari.md) | tamam | (bu commit) |
| [06-faz30-kapisi](steps/faz-30/06-faz30-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)
- Yedekte tabloları kilit altında kopyalamak (faz-30/05): kilit 28–132 ms, +236 MB; yerine cihazlar parça parça yazıldı.

## Devir notları (son 3)




### faz-30/04a-oidc-sunucu — tamam (1b9bff5)
- Ne var: fleet oidc.rs (`Oidc`, `Mapping`/`Rule`, `check_token`, `App::oidc_start`/`oidc_callback`, `b64url`, `form`); rsa.rs (`verify`, PKCS#1 v1.5 + SHA-256, Montgomery); `User.sso`; `GET /api/v1/oidc/start|callback`; `/info` `sso`; `serve --oidc-issuer/--oidc-client-id/--oidc-secret-file/--oidc-map`
- Sonraki adımın kullanacağı: `/info` `sso` (giriş düğmesi), `/api/v1/oidc/start`, `user_json` `sso`, `oidc::page` (hata sayfası, panel görünümüne alınacak)
- Çalıştır: `cargo test -p edgeslot-fleet --lib oidc::`
- Ölçüm: yok (sahte IdP ile tam akış + 6 red testi, x86)
- Karar: D-202
- Açık: rol/kapsam her girişte IdP'den yeniden yazılır (admin değişikliği bir sonraki girişe kadar); gerçek IdP ile denenmedi (dış hesap gerekir)

### faz-30/04b-oidc-panel — tamam (08b630a)
- Ne var: `GET /api/v1/sso` (oturumsuz: düğme ve `--oidc-label`); oidc.rs `card`/`page` panel görünümlü sayfa (CSP'li), eşleşmesiz girişe sade mesaj; panel giriş ekranında "Sign in with …" (`ssoButton`), Users & access'te SSO rozeti, parola sıfırlama yok; scripts/mock_idp.py (sahte IdP, test anahtarı); FLEET.md ve SECURITY.md SSO bölümleri
- Sonraki adımın kullanacağı: kapı için `python3 scripts/mock_idp.py --port N` + `serve --oidc-*`
- Çalıştır: `python3 scripts/mock_idp.py --port 9440` ve FLEET.md "Single sign-on" komutu
- Ölçüm: yok (Playwright x86: iris-op izmir kapsamlı operatör, 6/24 cihaz; bob reddedildi; SSO kullanıcısına parola girişi 401; `results/2026-12-13-oidc-panel.json`)
- Karar: yok (D-202 geçerli)
- Açık: giriş ekranındaki 2FA kod alanı `.field` kuralı yüzünden hep görünüyordu; genel `[hidden]` kuralıyla düzeldi

### faz-30/05-yedek-kalintilari — tamam (bu commit)
- Ne var: store.rs `backup_spool` (küçük tablolar + olay dosyası uzunlukları tek kilitte, `devices_json` `BACKUP_CHUNK`=256'şar kilitte), `events_where(needles, keep)` (kilit dışında okuma, satır ön süzgeci; `all_events` bunu kullanır); report.rs `REPORT_NEEDLES`; history.rs `check_file` (parça parça); main.rs çevrimdışı yedek geçmişi dosyadan akıtır; examples/audit_scan.rs
- Sonraki adımın kullanacağı: kapı için `scripts/history_load.py --runs quiet,backup`, `cargo run -p edgeslot-fleet --release --example audit_scan`
- Çalıştır: `cargo test -p edgeslot-fleet --lib backup::`
- Ölçüm (x86, 10k+10k): yedekte en uzun nabız 37,6 ms (önce 141; sessiz 39,0), RSS +13 MB; 1 M olay: rapor okuması 190 ms, +6 MB, kilit beklemesi yok (eski 356 ms kilit); çevrimdışı yedek 13,9 MB (`results/2026-12-13-backup-chunks.json`)
- Karar: D-203
- Açık: varsayılan döndürme ~200 bin olay tutar; 1 M ancak büyük `events_max` ile
