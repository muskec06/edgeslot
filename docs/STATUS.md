# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-31/04-toplu-olay-ozeti
**Rapor sayacı:** 3/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-13-faz-30-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM), Faz 12 (2026-12-07, x86 + aarch64 bulut VM), Faz 13 (2026-12-07, x86 + aarch64 bulut VM), Faz 14 (2026-12-07, x86 + aarch64 bulut VM), Faz 15 (2026-12-08, x86 + aarch64 bulut VM), Faz 16 (2026-12-08, x86 + aarch64 bulut VM), Faz 17 (2026-12-08, x86 + aarch64 bulut VM), Faz 18 (2026-12-08, x86), Faz 19 (2026-12-08, x86), Faz 20 (2026-12-09, x86), Faz 21 (2026-12-09, x86), Faz 22 (2026-12-10, x86), Faz 23 (2026-12-10, x86), Faz 24 (2026-12-10, x86), Faz 25 (2026-12-11, x86), Faz 26 (2026-12-11, x86), Faz 27 (2026-12-12, x86), Faz 28 (2026-12-12, x86), Faz 29 (2026-12-12, x86), Faz 30 (2026-12-13, x86)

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
| 30 | Kurumsal kimlik ve saha yönetimi: kapsamlı geçmiş, toplu etiket, anahtar süresi, OIDC, yedek kalıntıları | 7 | tamam (x86; kart ölçülmedi) |
| 31 | Saha ölçeğinde işletme: sahalar görünümü, etiket değişkenleri, oturum yönetimi, toplu olay özeti | 5 | aktif (kapı: devam, D-204) |

## Faz 31

**Saha ölçeğinde işletme: sahaları yan yana gösteren görünüm, yapılandırmada etiket değişkenleri, oturum yönetimi, toplu değişikliklerde tek olay (kapı kararı: devam, D-204). Kart yok (D-049): ölçümler x86.**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-saha-gorunumu](steps/faz-31/01-saha-gorunumu.md) | tamam | (4ecc066) |
| [02-etiket-degiskenleri](steps/faz-31/02-etiket-degiskenleri.md) | tamam | (7a03852) |
| [03-oturum-yonetimi](steps/faz-31/03-oturum-yonetimi.md) | tamam | (bu commit) |
| [04-toplu-olay-ozeti](steps/faz-31/04-toplu-olay-ozeti.md) | bekliyor |  |
| [05-faz31-kapisi](steps/faz-31/05-faz31-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)
- Yedekte tabloları kilit altında kopyalamak (faz-30/05): kilit 28–132 ms, +236 MB; yerine cihazlar parça parça yazıldı.

## Devir notları (son 3)

### faz-31/03-oturum-yonetimi — tamam (bu commit)
- Ne var: users.rs `Sessions` (`Session{id,opened,last_used,expires,addr,via,agent}`, `Origin::of`, `of_user`, `counts`, `close_id`), `GET/DELETE users/{me|ad}/sessions[/id]`, `session.close` olayı; oidc.rs `session_secs` + `--oidc-session-hours`; `/info` `sso_user`; panel: Users'ta oturum sütunu/listesi, hesapta "Your sessions", süresi biten SSO oturumu IdP'ye döner
- Sonraki adımın kullanacağı: `App::sessions`, `Caller::token_only`
- Çalıştır: `cargo test -p edgeslot-fleet --lib sessions_are`
- Ölçüm (x86, gerçek HTTP): kapatılan oturum 401, diğeri 200; her yerden çıkış 401; SSO oturumu 1 sa, kapatılınca panel IdP'ye döndü (`results/2026-12-13-sessions.json`)
- Karar: rol/kapsam/parola/2FA değişikliği ve silme oturumları hemen kapatır (önceden de böyleydi, test ve belgeye girdi); son kullanım 30 sn'de bir güncellenir
- Açık/sorun: panelde sayfa değişirken gelen oturum listesi yarışı bulundu, düzeltildi

### faz-31/02-etiket-degiskenleri — tamam (7a03852)
- Ne var: fill.rs (`Template::parse/fill/values`, `Fill{rev,vals,bump}`, `Cache`: şablon + cihaz başına imza), configs.rs `App::configs_for` (heartbeat), `device_state(.., keys, ..)` `missing_label`, `POST configs/<id>/preview`; store `Device.fills`; panel "What a device gets" kartı
- Sonraki adımın kullanacağı: `App.fills`, olay türü `config.refill`
- Çalıştır: `python3 scripts/config_fill.py` (gerçek edgeslotd + ajan, 3 kart)
- Ölçüm (x86): iki kart kendi metnini 3,5 sn'de uyguladı; etiket değişimi 3,5 sn'de yeni metin (set rev 1, cihaz rev 2), diğer kart değişmedi; eksik etiket gelince 2,0 sn (`results/2026-12-13-config-fill.json`)
- Karar: D-205

### faz-31/01-saha-gorunumu — tamam (4ecc066)
- Ne var: sites.rs (`App::sites`: değer başına cihaz/çevrimiçi/sorunlu, 24 sa oran, 96×15 dk eğri, en kötü 5), `GET /api/v1/sites` + scope.rs kolu (kapsamlı hesap yalnız kendi değeri); app.js `sitesView`/`siteChart`, NAV "Sites"
- Sonraki adımın kullanacağı: `App.history_by`, `devices::group_counts`
- Çalıştır: `cargo test -p edgeslot-fleet --lib sites_side`
- Ölçüm (x86): demo 24/4 saha: kocaeli 0/6 çevrimiçi %98,6, ankara 4/6 %82,2 (`results/2026-12-13-sites.json`)
- Karar: "sorunlu" yalnız çevrimiçi ve eklentisi çökmüş cihazı sayar (çevrimdışının raporu bayat), Overview ile aynı

