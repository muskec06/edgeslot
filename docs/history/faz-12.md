
### faz-12/01-kapsam — tamam (e7ba71f)
- Ne var: D-115 (kapı: devam, kapsam taslaktaki gibi); Faz 11 tablosu ve eski notlar docs/history/faz-11.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-12/02-hazir-isareti.md; supervisor.rs `deps_ready`/`slot_ready`, import.rs `ready_port`
- Karar: filo paneli, yayın, kart yine ertelendi (kullanıcı kararı)

### faz-12/02-hazir-isareti — tamam (2afd528)
- Ne var: manifest `after_timeout` (varsayılan 60 s, 0 = sonsuz); supervisor.rs `Slot.waiting_since`, `after_timeout()`, süre dolunca uyarı + başlat; run dosyası "waiting for X (N s of T s)" (5 s'de bir); import `--ready-port <port>|none`; compose ready_port yalnız healthcheck/yayımlanan port; `--try` port açılmazsa `--ready-port` önerir
- Sonraki adımın kullanacağı: `Manifest.after_timeout`, `AFTER_TIMEOUT_DEFAULT`
- Çalıştır: `sudo python3 scripts/after_timeout_check.py --out results/<ad>.json` (~70 s; root + ağ)
- Ölçüm (x86 konteyner): ready_port 8094 açılmayan telegraf'a bağlı mosquitto 60,06 s'de başladı (uyarıyla); `--ready-port none` ile 0,05 s. Kart: ölçülmedi
- Karar: D-116
