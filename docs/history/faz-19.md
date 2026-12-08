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

