# Faz 31 — tablo ve eski devir notları

## Faz 31

**Saha ölçeğinde işletme: sahaları yan yana gösteren görünüm, yapılandırmada etiket değişkenleri, oturum yönetimi, toplu değişikliklerde tek olay (kapı kararı: devam, D-204). Kart yok (D-049): ölçümler x86.**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-saha-gorunumu](steps/faz-31/01-saha-gorunumu.md) | tamam | (4ecc066) |
| [02-etiket-degiskenleri](steps/faz-31/02-etiket-degiskenleri.md) | tamam | (7a03852) |
| [03-oturum-yonetimi](steps/faz-31/03-oturum-yonetimi.md) | tamam | (ddeef2b) |
| [04-toplu-olay-ozeti](steps/faz-31/04-toplu-olay-ozeti.md) | tamam | (7591b87) |
| [05-faz31-kapisi](steps/faz-31/05-faz31-kapisi.md) | tamam | (937b109) |

### faz-31/01-saha-gorunumu — tamam (4ecc066)
- Ne var: sites.rs (`App::sites`: değer başına cihaz/çevrimiçi/sorunlu, 24 sa oran, 96×15 dk eğri, en kötü 5), `GET /api/v1/sites` + scope.rs kolu (kapsamlı hesap yalnız kendi değeri); app.js `sitesView`/`siteChart`, NAV "Sites"
- Sonraki adımın kullanacağı: `App.history_by`, `devices::group_counts`
- Çalıştır: `cargo test -p edgeslot-fleet --lib sites_side`
- Ölçüm (x86): demo 24/4 saha: kocaeli 0/6 çevrimiçi %98,6, ankara 4/6 %82,2 (`results/2026-12-13-sites.json`)
- Karar: "sorunlu" yalnız çevrimiçi ve eklentisi çökmüş cihazı sayar (çevrimdışının raporu bayat), Overview ile aynı

### faz-31/04-toplu-olay-ozeti — tamam (7591b87)
- Ne var: store.rs `Event.devices` + `Event::about`, `Tx::event_on`; groups.rs `event_visible`, `event_view` (sayı, kapsamlıya kendi sayısı), toplu değişiklikte tek `device.bulk`; cihaz olayları `about` ile; CSV'de kimlikler; panel zaman çizelgesinde "N devices"
- Sonraki adımın kullanacağı: `scripts/bulk_events.py --old BIN`
- Çalıştır: `python3 scripts/bulk_events.py`
- Ölçüm (x86, 1000 cihaz): olay 1001 satır/183 KB → 1 satır/11 KB; istek 207–343 ms (önce 234–329 ms, süreyi cihaz kaydı yazımı belirliyor) (`results/2026-12-13-bulk-events.json`)
- Karar: D-206

### faz-31/03-oturum-yonetimi — tamam (ddeef2b)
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

### faz-31/05-faz31-kapisi — tamam (937b109)
- Ne var: scripts/gate_faz31.py (`check_sites`, `check_config_fill` gerçek ajan, `check_sessions` sahte IdP + `--oidc-session-hours`, `check_bulk_events` + `verify-events` + 1000 cihaz; önceki kapıların kontrolleri), Faz 32 adım dosyaları
- Sonraki adımın kullanacağı: configs.rs `configs_for`, rollouts.rs dalga mantığı, scripts/config_fill.py düzeni
- Çalıştır: `python3 scripts/gate_faz31.py --out results/<tarih>-gate-faz31.json`
- Ölçüm (x86): 27/27; yedekte en uzun 44,6 ms; 1 M olay 178 ms kilitsiz; birim 108/112/90 (`results/2026-12-13-gate-faz31.json`)
- Karar: D-207
