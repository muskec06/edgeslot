# Faz 31 — eski devir notları

### faz-31/01-saha-gorunumu — tamam (4ecc066)
- Ne var: sites.rs (`App::sites`: değer başına cihaz/çevrimiçi/sorunlu, 24 sa oran, 96×15 dk eğri, en kötü 5), `GET /api/v1/sites` + scope.rs kolu (kapsamlı hesap yalnız kendi değeri); app.js `sitesView`/`siteChart`, NAV "Sites"
- Sonraki adımın kullanacağı: `App.history_by`, `devices::group_counts`
- Çalıştır: `cargo test -p edgeslot-fleet --lib sites_side`
- Ölçüm (x86): demo 24/4 saha: kocaeli 0/6 çevrimiçi %98,6, ankara 4/6 %82,2 (`results/2026-12-13-sites.json`)
- Karar: "sorunlu" yalnız çevrimiçi ve eklentisi çökmüş cihazı sayar (çevrimdışının raporu bayat), Overview ile aynı
