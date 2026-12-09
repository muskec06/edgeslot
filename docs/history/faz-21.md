# Faz 21 — eski devir notları

### faz-21/01-cihaz-metrikleri — tamam (cbd2b92)
- Ne var: edgeslot-fleet metrics.rs (Metrics: record, view, trend, forget; 6 sa/60 s + 24 sa/300 s halka, 16 baytlık nokta); nabızda kayıt; `GET /devices/<id>/metrics?span=1h|6h|24h`, listede `mem_trend`; demo 6 saat geriye doldurur, belleği dalgalı; panelde cihaz sayfasında "Metrics" kartı (bellek çizgisi, aralık başına yeniden başlatma çubukları, ipucu), listede bellek eğilim çizgisi
- Sonraki adımın kullanacağı: `App::metrics` (nabız gövdesinden; yeni alan eklenirse `Point`'e)
- Çalıştır: `cargo test -p edgeslot-fleet --lib metrics`
- Ölçüm (x86): demo 48 cihazda sunucu RSS açılışta 4,5 MB, panel turundan sonra 9,3 MB; tahmin 5000 cihaz × ~10 KB ≈ 52 MB metrik (ölçülmedi → faz-21/04)
- Karar: D-148
- Açık/sorun: nabız gecikmesi ve CPU yok (ajan göndermiyor); sunucu yeniden başlayınca metrikler boş

### faz-21/02-uzaktan-eylemler — tamam (4410297)
- Ne var: edgeslotd supervisor.rs (RESTART_STAMP: damga değişince eklenti durumundan bağımsız yeniden başlar); edgeslot-fleet actions.rs (Action kaydı, actions_api, actions_result, for_heartbeat, mark_sent, TTL 10 dk); edgeslot-tool fleet.rs (ActionRequest, restart_plugin, Fleet::run_actions, fleet-actions.json); demo cihazları yanıtlar; panelde eklenti satırında yeniden başlat düğmesi + durum notu, Activity'de "Actions"
- Sonraki adımın kullanacağı: olaylar `action.request|done|failed`; yeni eylem türü `ACTIONS`'a + ajan `run_actions` eşlemesine
- Çalıştır: `cargo test -p edgeslot-tool --test fleet remote_restart` ve `cargo test -p edgeslotd --test live_update restart_stamp`
- Ölçüm: yok (işlevsel); 556 test; gerçek edgeslotd PID değişimi testte doğrulandı (x86); results/panel/2026-12-09-dark-device-restart.png
- Karar: D-149
- Açık/sorun: istek bir sonraki nabızla gider (kurulum varsayılanı 300 s); "şimdi güncelle" çıkarıldı (ajan her nabızda zaten tur atıyor; anlamı için itme kanalı gerekir)

### faz-21/03-bildirim-baglantilari — tamam (ce84e0a)
- Ne var: edgeslot-fleet alerts.rs (Format, target: `slack:`/`teams:`/`generic:` öneki veya ana makineden tanıma, render: Slack metni + bağlantı, Teams Adaptive Card 1.4; resolved_message türe göre "geri geldi" metni; App::alert_link); `--public-url` (info'da `public_url`); panelde biçim seçimi + bağlantı ipucu
- Sonraki adımın kullanacağı: genel JSON'da yeni alanlar `message`, `url`
- Çalıştır: `cargo test -p edgeslot-fleet --lib alerts`
- Ölçüm: yok (işlevsel); results/panel/2026-12-09-dark-alerts-formats.png
- Karar: D-150
- Açık/sorun: gerçek Slack/Teams'e gönderilmedi (dış hesap gerekir); biçimler belgelere göre

### faz-21/04-olcek — tamam (f50310a)
- Ne var: examples/fleet_load.rs (N sanal cihaz, imzalı nabız, gerçek HTTP, panel yoklaması, /proc ölçümü), scripts/fleet_scale.py; düzeltmeler: liste kilit altında yalnız düz satır kopyalar (Row), `offset`/`limit`/`total`, nonce budaması saniyede bir, summary ayırmasız, kayıt yazımı 300 s'de bir, panel en çok 500 satır çizer; `Signer::from_seed`
- Sonraki adımın kullanacağı: `GET /devices?offset=&limit=` → `{devices,total}`
- Çalıştır: `python3 scripts/fleet_scale.py --devices 5000 --seconds 60`
- Ölçüm (x86 VM, 4 CPU, musl ikili, 30 s nabız, panel 5 s): p99 1000: 2,3 ms · 5000: 2,4 ms · 10000: 12,3 ms (önce 35 ms); RSS 10/40/76 MB; CPU %1,8/7,5/14; disk 16/75/141 KB/s; kart ölçülmedi
- Karar: D-151
- Açık/sorun: tam cihaz listesi 10000'de 117 ms (3,3 MB), panel sayfaları hâlâ tamamını çekiyor; tek sıçrama max 240 ms

### faz-21/05-saha-verisi — tamam (bc6e1c1)
- Ne var: manifest `[fleet] preview` (edgeslotd manifest.rs Fleet, read_preview_file; supervisor `EDGESLOT_PREVIEW` = work/.edgeslot-preview.json); modbus-reader preview.rs (10 s'de bir atomik yazım); ajan fleet.rs `previews()` (O_NOFOLLOW, 8 KiB, yalnız bildirilen anahtarlar) → nabızda `preview`; sunucu clean_preview, cihaz görünümünde `preview`; panel "Live data" kartı (birim soneki, bayat işareti); demo sayaç/sıcaklık değerleri
- Sonraki adımın kullanacağı: `GET /devices/<id>` → `preview{plugin:{values,time}}`
- Çalıştır: `cargo test -p modbus-reader --test plugin declared_preview` ve `cargo test -p edgeslot-tool --test fleet declared_preview`
- Ölçüm: yok (işlevsel, x86); results/panel/2026-12-09-dark-device-live.png
- Karar: D-152
- Açık/sorun: zincir iki testte (gerçek süpervizör+sim → dosya; ajan → sunucu), tek süreçte birleşik değil (kapıda); eski edgeslotd `[fleet]`'li manifesti reddeder; edgeslotd `sdks` testi check yükü altında bir kez 60 s zaman aşımı verdi (tek başına 2 s, yeniden check temiz)

### faz-21/06-faz21-kapisi — tamam (6ac6a9c)
- Ne var: scripts/gate_faz21.py (metrics, restart, field, alerts, scale, units; `--keep`/`--quick`), results/2026-12-09-gate-faz21.json (6/6), demo 24 saat geri doldurur, Faz 22 adım dosyaları, faz raporu
- Sonraki adımın kullanacağı: kapı düzeni (iki gerçek kart: testee + modbus-reader/modbus-sim)
- Çalıştır: `python3 scripts/gate_faz21.py --out results/<tarih>-gate-faz21.json` (~8 dk)
- Ölçüm (x86): gerçek edgeslotd'de yeniden başlatma 3,0 s (nabız 2 s); FIRING 6,5 s, RESOLVED geri gelişten 122 s; saha değeri ilk turda (5 s yaşında); 5000 cihaz p99 2,3 ms, RSS 33 MB; edgeslot-fleet musl x86_64 2,06 MB; kart ölçülmedi
- Karar: D-153 (kapı: devam, Faz 22)
- Açık/sorun: yeni konulu eklenti edgeslotd yeniden başlatması ister (kapıda bir kez yeniden başlatıldı) → faz-22/02

## Faz 21

**Operasyon derinliği ve ölçek: cihaz metrikleri, uzaktan eylemler, bildirim bağlantıları, ölçek ölçümü, saha verisi önizlemesi (kapı kararı: devam, D-147). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-cihaz-metrikleri](steps/faz-21/01-cihaz-metrikleri.md) | tamam | (cbd2b92) |
| [02-uzaktan-eylemler](steps/faz-21/02-uzaktan-eylemler.md) | tamam | (4410297) |
| [03-bildirim-baglantilari](steps/faz-21/03-bildirim-baglantilari.md) | tamam | (ce84e0a) |
| [04-olcek](steps/faz-21/04-olcek.md) | tamam | (f50310a) |
| [05-saha-verisi](steps/faz-21/05-saha-verisi.md) | tamam | (bc6e1c1) |
| [06-faz21-kapisi](steps/faz-21/06-faz21-kapisi.md) | tamam | (6ac6a9c) |
