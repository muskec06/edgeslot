# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-20/06-faz20-kapisi
**Rapor sayacı:** 1/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-09-faz-20-ara-1.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM), Faz 12 (2026-12-07, x86 + aarch64 bulut VM), Faz 13 (2026-12-07, x86 + aarch64 bulut VM), Faz 14 (2026-12-07, x86 + aarch64 bulut VM), Faz 15 (2026-12-08, x86 + aarch64 bulut VM), Faz 16 (2026-12-08, x86 + aarch64 bulut VM), Faz 17 (2026-12-08, x86 + aarch64 bulut VM), Faz 18 (2026-12-08, x86), Faz 19 (2026-12-08, x86)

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
| 20 | Ürünleşme: roller, uyarılar, günlük, kurulum, demo | 6 | aktif (kapı: devam, D-141) |

## Faz 20

**Ürünleşme: kullanıcılar/roller, uyarılar, canlı günlük, tek satır kurulum, yatırımcı demosu (kapı kararı: devam, D-141). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kullanicilar-roller](steps/faz-20/01-kullanicilar-roller.md) | tamam | (3ed92aa) |
| [02-uyarilar](steps/faz-20/02-uyarilar.md) | tamam | (acba4d7) |
| [03-canli-gunluk](steps/faz-20/03-canli-gunluk.md) | tamam | (ad9ce3c) |
| [04-kurulum](steps/faz-20/04-kurulum.md) | tamam | (ffe3ff3) |
| [05-yatirimci-demo](steps/faz-20/05-yatirimci-demo.md) | tamam | (bu commit) |
| [06-faz20-kapisi](steps/faz-20/06-faz20-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-20/03-canli-gunluk — tamam (ad9ce3c)
- Ne var: edgeslot-fleet logs.rs (Logs, Watch, requests, logs_watch, logs_upload); nabız yanıtında `logs`; edgeslot-tool fleet.rs (LogRequest, read_log, Fleet::follow_logs), ajan `--state-dir`; demo cihazları sahte günlük satırı yollar; panelde cihaz sayfasında "Logs" kartı (eklenti seçimi, canlı, takip, WARN/ERROR renkli)
- Sonraki adımın kullanacağı: ajan systemd biriminde `--state-dir` edgeslotd'unkiyle aynı olmalı
- Çalıştır: `cargo test -p edgeslot-tool --test fleet a_watched_plugin_log`
- Ölçüm: yok (işlevsel); results/panel/2026-12-09-dark-device-logs.png, konsol hatası yok
- Karar: D-144
- Açık/sorun: izleme sırasında ajan yalnız günlük yükler, kurulum turu `--every`'de kalır; satırlar yalnız sunucu belleğinde

### faz-20/04-kurulum — tamam (ffe3ff3)
- Ne var: edgeslot-fleet dist.rs (`GET /install.sh`, `/dist/<dosya>`, `/dist/keys/<ad>.pub`, `/dist/fleet.env`), `serve --dist DIR [--dist-repo] [--dist-channel]`; install.sh `--fleet --enroll-token --name` (jeton 600 izinli agent.env'de, birimde Delegate=yes, `--prefix`'te birimler yazılır); packaging/edgeslot-fleet.service, Caddyfile.example; panel Enrollment tek satır komutu; check.sh'de ShellCheck aşaması
- Sonraki adımın kullanacağı: `curl -fsSL <sunucu>/install.sh | sudo sh -s -- --fleet <sunucu> --enroll-token ese_...`
- Çalıştır: `FLEET_BIN=target/x86_64-unknown-linux-musl/release/edgeslot-fleet sh scripts/test_install_sh.sh <dist>`
- Ölçüm: yok (işlevsel); kurulum testi 22/22 (7'si filo), ShellCheck temiz; results/panel/2026-12-09-dark-enroll-install.png
- Karar: D-145
- Açık/sorun: gerçek systemd'li temiz kapsayıcıda/kartta denenmedi (--prefix ile sınandı); sürüm anahtarı ilk kullanımda güvenle alınıyor

### faz-20/05-yatirimci-demo — tamam (bu commit)
- Ne var: edgeslot-fleet demo.rs (`serve --demo N --story`: CHAPTERS 8 bölüm, Story, act, operate, Fleet::tell; kocaeli 110–220 s çevrimdışı, `poll_ms = 0` reddi); info'da `story`; summary'de `last_24h`; panelde hikâye bandı ve "Last 24 hours" kartı; scripts/demo_video.js; docs/DEMO.md (TR/EN konuşma akışı, sorular)
- Sonraki adımın kullanacağı: `node scripts/demo_video.js <url> <token> <dir>` (çıkış 1 = konsol hatası), `GET /api/v1/info` → `story.chapter`
- Çalıştır: `cargo test -p edgeslot-fleet --lib story`
- Ölçüm: yok (işlevsel); results/demo/2026-12-09-story.mp4 (6 dk gerçek zaman, 4× hızla 92 s, 1280 px) + 10 görüntü; demo_video konsol hatası yok; 548 test
- Karar: D-146
- Açık/sorun: hikâye veri klasörü başına bir kez anlamlı (tekrar için yeni `--data`); demo uyarı kuralı device.offline 1 dk
