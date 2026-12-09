# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-21/03-bildirim-baglantilari
**Rapor sayacı:** 2/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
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
| [01-cihaz-metrikleri](steps/faz-21/01-cihaz-metrikleri.md) | tamam | (cbd2b92) |
| [02-uzaktan-eylemler](steps/faz-21/02-uzaktan-eylemler.md) | tamam | (bu commit) |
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

### faz-20/06-faz20-kapisi — tamam (ca404c0)
- Ne var: scripts/gate_faz20.py (roller, webhook uyarısı açılır/kapanır, gerçek edgeslotd'den canlı günlük, temiz Alpine kapsayıcısında tek satır kurulum + kayıt, demo hikâyesi videosu, birim testleri, boyut), results/2026-12-09-gate-faz20.json (6/6), Faz 21 adım dosyaları, faz raporu
- Sonraki adımın kullanacağı: gate betiklerinde oturum çerezli istek `X-Edgeslot-Panel: 1` ister
- Çalıştır: `python3 scripts/gate_faz20.py --out results/<tarih>-gate-faz20.json` (~11 dk; demo 6 dk paralel)
- Ölçüm (x86): uyarı 8 s'de FIRING, geri gelince 122 s'de RESOLVED; günlük satırı 2 s'de; kapsayıcı kurulumu kayıtlı (x86_64); edgeslot-fleet musl x86_64 1,96 MB, aarch64 1,70 MB, gömülü panel 153 KB; kart ölçülmedi
- Karar: D-147 (kapı: devam, Faz 21; boyut kabul)
- Açık/sorun: RESOLVED bildirimi açılış mesajını tekrarlıyor ("is offline") → faz-21/03

### faz-21/01-cihaz-metrikleri — tamam (cbd2b92)
- Ne var: edgeslot-fleet metrics.rs (Metrics: record, view, trend, forget; 6 sa/60 s + 24 sa/300 s halka, 16 baytlık nokta); nabızda kayıt; `GET /devices/<id>/metrics?span=1h|6h|24h`, listede `mem_trend`; demo 6 saat geriye doldurur, belleği dalgalı; panelde cihaz sayfasında "Metrics" kartı (bellek çizgisi, aralık başına yeniden başlatma çubukları, ipucu), listede bellek eğilim çizgisi
- Sonraki adımın kullanacağı: `App::metrics` (nabız gövdesinden; yeni alan eklenirse `Point`'e)
- Çalıştır: `cargo test -p edgeslot-fleet --lib metrics`
- Ölçüm (x86): demo 48 cihazda sunucu RSS açılışta 4,5 MB, panel turundan sonra 9,3 MB; tahmin 5000 cihaz × ~10 KB ≈ 52 MB metrik (ölçülmedi → faz-21/04)
- Karar: D-148
- Açık/sorun: nabız gecikmesi ve CPU yok (ajan göndermiyor); sunucu yeniden başlayınca metrikler boş

### faz-21/02-uzaktan-eylemler — tamam (bu commit)
- Ne var: edgeslotd supervisor.rs (RESTART_STAMP: damga değişince eklenti durumundan bağımsız yeniden başlar); edgeslot-fleet actions.rs (Action kaydı, actions_api, actions_result, for_heartbeat, mark_sent, TTL 10 dk); edgeslot-tool fleet.rs (ActionRequest, restart_plugin, Fleet::run_actions, fleet-actions.json); demo cihazları yanıtlar; panelde eklenti satırında yeniden başlat düğmesi + durum notu, Activity'de "Actions"
- Sonraki adımın kullanacağı: olaylar `action.request|done|failed`; yeni eylem türü `ACTIONS`'a + ajan `run_actions` eşlemesine
- Çalıştır: `cargo test -p edgeslot-tool --test fleet remote_restart` ve `cargo test -p edgeslotd --test live_update restart_stamp`
- Ölçüm: yok (işlevsel); 556 test; gerçek edgeslotd PID değişimi testte doğrulandı (x86); results/panel/2026-12-09-dark-device-restart.png
- Karar: D-149
- Açık/sorun: istek bir sonraki nabızla gider (kurulum varsayılanı 300 s); "şimdi güncelle" çıkarıldı (ajan her nabızda zaten tur atıyor; anlamı için itme kanalı gerekir)
