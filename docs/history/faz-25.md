# Faz 25 devir notları

### faz-25/01-uc-guvenlik-denetimi-2 — tamam (a696b97)
- Ne var: SECURITY.md "Audit faz-25/01" (U1–U5); edgeslot-tool fleet.rs `write_config` (.config 0750, dosya 0640, slot sahibi), `write_private` (0600: fleet-desired.json, fleet-configs.json), `MAX_ANSWER` 16 MiB (`Capped`), `read_log` O_NOFOLLOW|O_NONBLOCK, `pin_server_key`, `plain_http_warning`; main.rs `--server-key`, `<cache>/agent.lock`; install.sh `--server-key`
- Sonraki adımın kullanacağı: yok (02 sunucu tarafı)
- Çalıştır: `cargo test -p edgeslot-tool --lib fleet::` · `cargo test -p edgeslot-tool --test fleet second_agent`
- Ölçüm: yok; fuzz: 3000 rastgele yanıt + anahtarla imzalı 2000 kötü adlı yapılandırma (x86)
- Karar: D-176
- Açık: `--server-key` ve https olmadan ilk temas anahtarı belirler (uyarı var); Landlock kartta denenmedi

### faz-25/02-webhook-dns-sabitleme — tamam (9b10a76)
- Ne var: edgeslot-tool http.rs `request_to(method, url, addr, ...)` (http: doğrudan adrese; https: curl `--resolve`, SNI/sertifika adı korunur, yönlendirme izlenmez); fleet alerts.rs `checked_addrs(t, allow_local, lookup)` (bir kez çöz + denetle), `send` (denetlenen adrese gönder; çözülmeyen ad hata, yeniden denenir)
- Sonraki adımın kullanacağı: yok
- Çalıştır: `cargo test -p edgeslot-fleet --lib a_webhook_goes_to` · `cargo test -p edgeslot-tool --test https`
- Ölçüm: yok
- Karar: D-177
- Açık: sunucunun giden HTTPS vekili (https_proxy) adı kendisi çözer; vekil kapsam dışı

### faz-25/03-nabiz-yukunde-gecmis — tamam (edab226)
- Ne var: scripts/history_load.py (10k cihazlık tam geçmiş + 10k nabız gönderen cihaz; `--history-every` 0 ile 10 karşılaştırması, sunucunun yazım satırları); examples/history_size.rs `--keep` (dolu veri klasörünü bırakır)
- Sonraki adımın kullanacağı: yok
- Çalıştır: `python3 scripts/history_load.py --devices 1000 --history 1000 --seconds 30`
- Ölçüm (x86, 4 CPU, yük üreticiyle aynı makine): nabız p99 1,9 ms (yazım yok) → 26,3 ms (10 s'de bir yazım, varsayılanın 30 katı); p50 0,47 ms; kilit ≤9 ms; 294 MB anlık görüntü 2,7 s; hata 0 (results/2026-12-11-fleet-history-load.json); hedef < 50 ms tuttu
- Karar: yok
- Açık: p99 artışının kaynağı ayrılmadı (kilit değil; CPU/disk senkronu olası); varsayılan 300 s ayrıca ölçülmedi

### faz-25/04-pencere-gorunurlugu — tamam (d535dd1)
- Ne var: fleet rollouts.rs `Rollout.window_wait` (bekleme `since`'ten sayılır; aşılınca `Skipped`, olay `rollout.window_skipped`); configs.rs `config_view` pencere yüzünden bekleyeni `waiting_window` sayar; devices.rs `GET /devices/<id>` → `windows` + `window_open`; panel: yayın formunda saat cinsinden bekleme sınırı, cihaz kutucuğunda "updates held … opens in", yapılandırmada "Waiting for window"
- Sonraki adımın kullanacağı: yok
- Çalıştır: `cargo test -p edgeslot-fleet --lib window` · `cargo test -p edgeslot-tool --test fleet maintenance_window`
- Ölçüm: yok; panel Playwright ile denendi, sayfa hatası 0 (x86)
- Karar: D-178
- Açık: takvim istisnaları ve yaz saati yok (kapsam dışı)

### faz-25/05-faz25-kapisi — tamam (bu commit)
- Ne var: scripts/gate_faz25.py (uç denetimi, DNS sabitleme, pencere, zaman aşımı, kilitleme, QR, günlük, nabız yükünde geçmiş, birim testleri, boyut); results/2026-12-11-gate-faz25.json; Faz 26 adım dosyaları
- Sonraki adımın kullanacağı: scripts/history_load.py (faz-26/01)
- Çalıştır: `python3 scripts/gate_faz25.py --quick`
- Ölçüm (x86): 9/9; nabız p99 1,7 → 22,1 ms (10 s'de bir geçmiş yazımı, en kötü 398 ms), kilit ≤7 ms
- Karar: D-179
- Açık: ilk tam koşuda edgeslot-tool testleri bir kez düştü (tekrarlanmadı; kapı artık hata kuyruğunu kaydediyor)

## Faz 25

**Güvenlik ve dayanıklılık: uç tarafın ikinci güvenlik denetimi (faz-23/24'te büyüyen ajan ve yapılandırma yolu), webhook DNS sabitleme, nabız yükünde geçmiş yazımı, bakım penceresi görünürlüğü (kapı kararı: devam, D-175). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-uc-guvenlik-denetimi-2](../steps/faz-25/01-uc-guvenlik-denetimi-2.md) | tamam | (a696b97) |
| [02-webhook-dns-sabitleme](../steps/faz-25/02-webhook-dns-sabitleme.md) | tamam | (9b10a76) |
| [03-nabiz-yukunde-gecmis](../steps/faz-25/03-nabiz-yukunde-gecmis.md) | tamam | (edab226) |
| [04-pencere-gorunurlugu](../steps/faz-25/04-pencere-gorunurlugu.md) | tamam | (d535dd1) |
| [05-faz25-kapisi](../steps/faz-25/05-faz25-kapisi.md) | tamam | (bu commit) |

