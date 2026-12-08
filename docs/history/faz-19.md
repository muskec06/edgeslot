# Faz 19 — eski devir notları

### faz-19/01-surumler — tamam (7fde928)
- Ne var: edgeslot-fleet releases.rs (`Repo::new|refresh|snapshot`, `view`: sürüm başına kanal/arch/boyut + nabızlardan running/rolled_back), `serve --repo --trust --repo-every`, `/api/v1/releases`, `/releases/refresh`; demo.rs `repo()` (demo için gerçek imzalı depo); panelde Releases sayfası; fleet → edgeslot-tool kütüphane bağımlılığı (yeni dış bağımlılık yok)
- Sonraki adımın kullanacağı: `App.repo` (`snapshot().index` → `Index::resolve`), cihaz `pins` (ajan pin'i eskiyse de kurar)
- Çalıştır: `edgeslot-fleet serve --data D --repo <depo> --trust <dir>`


### faz-19/02-dagitim-motoru — tamam (6967bf3)
- Ne var: edgeslot-fleet rollouts.rs (`Rollout`, `Target`, `plan()`, `App::create_rollout|rollouts_tick|rollout_api`): dalgalar (ring=canary önce), soak/restarts/timeout ölçütü, `max_failures`'ta durdurma + önceki sürüme pin, bitince başarısızları geri pin; API (preview, create, list, get, pause/resume/abort/rollback); FLEET.md "Rollouts"
- Sonraki adımın kullanacağı: `/api/v1/rollouts*`; demo cihazları pin'e henüz tepki vermiyor (03'te)
- Çalıştır: `cargo test -p edgeslot-fleet rollouts`
- Karar: kapanan dağıtımda cihazlar yeni sürüme pinli kalır (sonraki dağıtım pin'i değiştirir); eşik altı başarısızlık dalgayı bekletmez


### faz-19/03-panel-dagitim — tamam (68c23c0)
- Ne var: web/app.js (rolloutsView, newRolloutView, rolloutView: dalga çizelgesi, cihaz ızgarası, eylemler, günlük), app.css; demo.rs (Fleet::beat, Sim::follow: pin'e uyar, BAD=modbus-reader 1.5.0 çöker → cihazda geri alır), demo repoya mqtt-bridge 2.2.0
- Sonraki adımın kullanacağı: `#/rollouts[/new|/<id>]`, demo `enroll()+Fleet::beat()` elle saatle test edilebilir
- Çalıştır: `edgeslot-fleet serve --data D --demo 24` → Rollouts → New; `node scripts/panel_shots.js <url> <token> <out>` (~2 dk)
- Ölçüm: demo 24 cihaz, kötü sürüm kanaryada ~15 s'de durup geri alındı; iyi sürüm dalga dalga (x86). Görüntüler results/panel/2026-12-08-*rollout*.png; konsol hatası yok
- Açık/sorun: aarch64 edgeslot-fleet 1.36 MB (18/05'te 766 KB; muhtemelen 19/01'deki edgeslot-tool bağımlılığıyla büyüdü, incelenmedi)

### faz-19/04a-uzaktan-config — tamam (ca75859)
- Ne var: edgeslot-fleet configs.rs (ConfigSet, Revision, effective, for_heartbeat, config_api), api.rs server_key (`<data>/server.key`); sign.rs config_text/sign_config/verify_config; edgeslot-tool fleet.rs apply_configs, trusted_server_key; supervisor.rs copy_config + config.stamp ile yeniden başlatma
- Sonraki adımın kullanacağı: `GET/POST /api/v1/configs`, `GET /configs/<id>` (revisions, devices[state]), `POST /configs/<id>/revisions|rollback`, `DELETE`
- Çalıştır: `cargo test -p edgeslot-tool --test fleet; cargo test -p edgeslotd --test live_update`
- Karar: D-140 (imzalı config, TOFU sunucu anahtarı, yalnız artan revizyon, slot/.config → work/config)
- Açık/sorun: silinen set cihazda kalır; uygulanan config'in eklentiyi çökertmesi henüz "failed" sayılmıyor (yalnız yazma/imza hatası)

### faz-19/04b-panel-config — tamam (8d079b1)
- Ne var: web/app.js (configsView, newConfigView, configView: düzenleyici, revizyonlar, lineDiff/diffHtml, geri yükle, cihaz tablosu), app.css; demo.rs Sim.configs (eklentisi olan cihaz "applied"), kötü anlar artık 3. eklentide (dağıtılan mqtt/modbus'u vurmaz)
- Sonraki adımın kullanacağı: `#/configs[/new|/<id>]`; panel_shots.js config-new/edit/config/configs
- Çalıştır: `edgeslot-fleet serve --data D --demo 24` → Configuration → New config
- Ölçüm: demo 24 cihaz, 22/24 birkaç saniyede applied (2'si çevrimdışı), x86; konsol hatası yok
- Açık/sorun: demo cihazları imza doğrulamaz (gerçek ajan doğrular, 04a testi)

### faz-19/05-denetim-gruplar — tamam (1d6a75d)
- Ne var: edgeslot-fleet groups.rs (Filter, csv, utc, events_api, group_api: `GET /groups?by=`, `POST /devices/bulk`); store.rs olay günlüğü döndürme (8 MiB, 4 dosya; event_files, all_events); panel Groups sayfası + toplu değişiklik, Activity filtreleri ve CSV/JSON dışa aktarma; cihaz araması `site=izmir` etiketini de eşler
- Sonraki adımın kullanacağı: `GET /api/v1/events?kind=&device=&actor=&since=&until=&q=&format=csv|json`
- Çalıştır: `cargo test -p edgeslot-fleet --lib groups`
- Ölçüm: yok (işlevsel); panel görüntüleri results/panel/2026-12-08-dark-{groups,activity}.png, konsol hatası yok, CSV başlığı tarayıcıdan doğrulandı
- Karar: CSV'de `= + - @` ile başlayan değere `'` eklenir (tablolarda formül enjeksiyonu)

### faz-19/06-faz19-kapisi — tamam (bu commit)
- Ne var: scripts/gate_faz19.py (20 sanal kart, her biri gerçek edgeslotd + ajan; kayıt, iyi/kötü dağıtım, config rev/geri alma, denetim dışa aktarma, panel, birim testleri), results/2026-12-08-gate-faz19.json, Faz 20 adım dosyaları
- Sonraki adımın kullanacağı: `GATE_QUICK=1 python3 scripts/gate_faz19.py` (panel/birim atlanır, ~1,5 dk)
- Çalıştır: `python3 scripts/gate_faz19.py --out results/<tarih>-gate-faz19.json`
- Ölçüm (x86): 20 kart 2,4 s'de kayıtlı; iyi dağıtım 4 dalgada 43 s; kötü sürüm 6 s'de durdu (yalnız 2 kanarya kurdu, edgeslotd ikisinde de geri aldı); config rev 20 kartta ~5 s; kart ölçülmedi
- Karar: D-141 (kapı: devam, Faz 20)

## Faz 19

**OTA ve uzaktan yapılandırma (kapı kararı: devam, D-139). Sunucu depo indeksini okur, dalgalı dağıtım + otomatik durdurma/geri alma, panelde dağıtımlar, imzalı config, gruplar/denetim izi. Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-surumler](steps/faz-19/01-surumler.md) | tamam | (7fde928) |
| [02-dagitim-motoru](steps/faz-19/02-dagitim-motoru.md) | tamam | (6967bf3) |
| [03-panel-dagitim](steps/faz-19/03-panel-dagitim.md) | tamam | (68c23c0) |
| [04a-uzaktan-config](steps/faz-19/04a-uzaktan-config.md) | tamam | (ca75859) |
| [04b-panel-config](steps/faz-19/04b-panel-config.md) | tamam | (8d079b1) |
| [05-denetim-gruplar](steps/faz-19/05-denetim-gruplar.md) | tamam | (1d6a75d) |
| [06-faz19-kapisi](steps/faz-19/06-faz19-kapisi.md) | tamam | (bu commit) |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi
