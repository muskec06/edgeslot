# Faz 10 — eski devir notları

### faz-10/01-kapsam — tamam (b64751c)
- Ne var: D-106 (kapı: devam, kapsam taslaktaki gibi); Faz 9 tablosu ve eski notlar docs/history/faz-9.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-10/02-baslatma-sirasi.md; manifest.rs `validate_set`, supervisor.rs `start_all`/`tick`
- Karar: filo paneli, yayın, kart yine ertelendi (kullanıcı kararı)

### faz-10/02-baslatma-sirasi — tamam (db21fec)
- Ne var: manifest.rs `after`, `ready_port`, `after_cycle` (validate_set); supervisor.rs `State::Waiting`, `start`, `deps_ready`, `slot_ready`; import `--after`, ilk TCP portu `ready_port`; `--init` busybox uygulama adı düzeltmesi; scripts/after_check.py
- Sonraki adımın kullanacağı: `import::Options.after`, manifest `after`/`ready_port` (compose `depends_on` → `after`)
- Çalıştır: `python3 scripts/after_check.py --out results/<ad>.json` (root + ağ)
- Ölçüm (x86 konteyner): mosquitto ilk açılışta 2 s hazırlanırken telegraf `after` olmadan 4 yeniden başlatma, `after` ile 0 (3+3 tur; results/2026-12-06-after-mosquitto-telegraf.json). Kart: ölçülmedi
- Karar: D-107
- Açık/sorun: `--init` busybox bağlarında 127 ile düşüyordu (önceden var olan hata, düzeltildi)
