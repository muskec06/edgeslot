# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-21/01-cihaz-metrikleri
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-09-faz-20-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM), Faz 12 (2026-12-07, x86 + aarch64 bulut VM), Faz 13 (2026-12-07, x86 + aarch64 bulut VM), Faz 14 (2026-12-07, x86 + aarch64 bulut VM), Faz 15 (2026-12-08, x86 + aarch64 bulut VM), Faz 16 (2026-12-08, x86 + aarch64 bulut VM), Faz 17 (2026-12-08, x86 + aarch64 bulut VM), Faz 18 (2026-12-08, x86), Faz 19 (2026-12-08, x86), Faz 20 (2026-12-09, x86)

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
| 21 | Operasyon derinliği ve ölçek | 6 | aktif (kapı: devam, D-147) |

## Faz 21

**Operasyon derinliği ve ölçek: cihaz metrikleri, uzaktan eylemler, bildirim bağlantıları, ölçek ölçümü, saha verisi önizlemesi (kapı kararı: devam, D-147). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-cihaz-metrikleri](steps/faz-21/01-cihaz-metrikleri.md) | bekliyor |  |
| [02-uzaktan-eylemler](steps/faz-21/02-uzaktan-eylemler.md) | bekliyor |  |
| [03-bildirim-baglantilari](steps/faz-21/03-bildirim-baglantilari.md) | bekliyor |  |
| [04-olcek](steps/faz-21/04-olcek.md) | bekliyor |  |
| [05-saha-verisi](steps/faz-21/05-saha-verisi.md) | bekliyor |  |
| [06-faz21-kapisi](steps/faz-21/06-faz21-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-20/04-kurulum — tamam (ffe3ff3)
- Ne var: edgeslot-fleet dist.rs (`GET /install.sh`, `/dist/<dosya>`, `/dist/keys/<ad>.pub`, `/dist/fleet.env`), `serve --dist DIR [--dist-repo] [--dist-channel]`; install.sh `--fleet --enroll-token --name` (jeton 600 izinli agent.env'de, birimde Delegate=yes, `--prefix`'te birimler yazılır); packaging/edgeslot-fleet.service, Caddyfile.example; panel Enrollment tek satır komutu; check.sh'de ShellCheck aşaması
- Sonraki adımın kullanacağı: `curl -fsSL <sunucu>/install.sh | sudo sh -s -- --fleet <sunucu> --enroll-token ese_...`
- Çalıştır: `FLEET_BIN=target/x86_64-unknown-linux-musl/release/edgeslot-fleet sh scripts/test_install_sh.sh <dist>`
- Ölçüm: yok (işlevsel); kurulum testi 22/22 (7'si filo), ShellCheck temiz; results/panel/2026-12-09-dark-enroll-install.png
- Karar: D-145
- Açık/sorun: gerçek systemd'li temiz kapsayıcıda/kartta denenmedi (--prefix ile sınandı); sürüm anahtarı ilk kullanımda güvenle alınıyor

### faz-20/05-yatirimci-demo — tamam (f66785b)
- Ne var: edgeslot-fleet demo.rs (`serve --demo N --story`: CHAPTERS 8 bölüm, Story, act, operate, Fleet::tell; kocaeli 110–220 s çevrimdışı, `poll_ms = 0` reddi); info'da `story`; summary'de `last_24h`; panelde hikâye bandı ve "Last 24 hours" kartı; scripts/demo_video.js; docs/DEMO.md (TR/EN konuşma akışı, sorular)
- Sonraki adımın kullanacağı: `node scripts/demo_video.js <url> <token> <dir>` (çıkış 1 = konsol hatası), `GET /api/v1/info` → `story.chapter`
- Çalıştır: `cargo test -p edgeslot-fleet --lib story`
- Ölçüm: yok (işlevsel); results/demo/2026-12-09-story.mp4 (6 dk gerçek zaman, 4× hızla 92 s, 1280 px) + 10 görüntü; demo_video konsol hatası yok; 548 test
- Karar: D-146
- Açık/sorun: hikâye veri klasörü başına bir kez anlamlı (tekrar için yeni `--data`); demo uyarı kuralı device.offline 1 dk

### faz-20/06-faz20-kapisi — tamam (bu commit)
- Ne var: scripts/gate_faz20.py (roller, webhook uyarısı açılır/kapanır, gerçek edgeslotd'den canlı günlük, temiz Alpine kapsayıcısında tek satır kurulum + kayıt, demo hikâyesi videosu, birim testleri, boyut), results/2026-12-09-gate-faz20.json (6/6), Faz 21 adım dosyaları, faz raporu
- Sonraki adımın kullanacağı: gate betiklerinde oturum çerezli istek `X-Edgeslot-Panel: 1` ister
- Çalıştır: `python3 scripts/gate_faz20.py --out results/<tarih>-gate-faz20.json` (~11 dk; demo 6 dk paralel)
- Ölçüm (x86): uyarı 8 s'de FIRING, geri gelince 122 s'de RESOLVED; günlük satırı 2 s'de; kapsayıcı kurulumu kayıtlı (x86_64); edgeslot-fleet musl x86_64 1,96 MB, aarch64 1,70 MB, gömülü panel 153 KB; kart ölçülmedi
- Karar: D-147 (kapı: devam, Faz 21; boyut kabul)
- Açık/sorun: RESOLVED bildirimi açılış mesajını tekrarlıyor ("is offline") → faz-21/03
