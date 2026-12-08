# Faz 19 — eski devir notları

### faz-19/01-surumler — tamam (7fde928)
- Ne var: edgeslot-fleet releases.rs (`Repo::new|refresh|snapshot`, `view`: sürüm başına kanal/arch/boyut + nabızlardan running/rolled_back), `serve --repo --trust --repo-every`, `/api/v1/releases`, `/releases/refresh`; demo.rs `repo()` (demo için gerçek imzalı depo); panelde Releases sayfası; fleet → edgeslot-tool kütüphane bağımlılığı (yeni dış bağımlılık yok)
- Sonraki adımın kullanacağı: `App.repo` (`snapshot().index` → `Index::resolve`), cihaz `pins` (ajan pin'i eskiyse de kurar)
- Çalıştır: `edgeslot-fleet serve --data D --repo <depo> --trust <dir>`

