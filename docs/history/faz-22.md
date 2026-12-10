# Faz 22 devir notları

### faz-22/01-anlik-kanal — tamam (7556314)
- Ne var: http.rs Parker/Park (bağlantı iş parçacığısız bekler; wake, wake_all, expire, kuşak sayacı); store.rs on_put kancası (devices → wake(id), configs → wake_all); devices.rs `POST /devices/<id>/wait` (imzalı, ≤25 s); eylem/günlük izleme uyandırır; ajan nabız arasında bekler, uyanınca tur (en çok 2 s'de bir), kurulumdan sonra hemen bildirir; fleet_load `--waiters`; servis LimitNOFILE=65536
- Sonraki adımın kullanacağı: `app.parker.wake(id)` / `wake_all()`; yeni "iş var" koşulu `wait()`'e
- Çalıştır: `cargo test -p edgeslot-tool --test fleet a_waiting_agent` ve `cargo test -p edgeslot-fleet --lib parked_connections`
- Ölçüm (x86): gerçek edgeslotd + ajan, 300 s nabız: yeniden başlatma 0,55 s (done 0,66 s); 5000 cihazın hepsi beklerken nabız p99 8 ms, RSS 47 MB, hata yok (results/2026-12-09-fleet-wait.json); kart ölçülmedi
- Karar: D-154
- Açık/sorun: ters vekil okuma zaman aşımı > 25 s olmalı (belgelendi); kurulumdan önceki nabızda eklenti görünmüyordu (düzeltildi: kurulumdan sonra hemen bildirim)

### faz-22/02-canli-konu — tamam (68b3e8b)
- Ne var: edgeslotd bus.rs (`Bus` artık `RwLock<BTreeMap<String, Arc<Topic>>>`; `check`, `add_manifest`, `get` → `Option<Arc<Topic>>`); supervisor `replace`/`add` yeni konunun halkasını uygularken yaratır
- Var olan konunun `record_size` değişikliği eski gibi reddedilir ("not applied"); konu silinmez (kullanılmayan halka edgeslotd yeniden başlayana dek kalır)
- Testler: tests/bus.rs `a_topic_added_while_running_reaches_its_subscriber`; live_update/rollback yeni davranışa çevrildi (yeni konu uygulanır, boyut değişikliği reddedilir)
- Çalıştır: `python3 scripts/gate_faz21.py --quick` (gw-2'de edgeslotd yeniden başlatması kaldırıldı; saha verisi ilk turda geldi, x86)
- Karar: D-155
- Açık/sorun: `sdks` testi (rust_publisher_c_and_python_subscribers) check yükünde 2 kez 60 s'de takıldı (c-sub hazır, kayıt yok); tek başına ve 8 paralel×3 koşuda geçiyor. Zaman aşımı artık tüm eklenti loglarını basıyor; tekrarında kök neden oradan.

### faz-22/03-buyuk-filo-paneli — tamam (1354400)
- Ne var: fleet devices.rs `list()` (q etiket eşleşmesi, `selector`, `state=healthy|degraded|attention|active`, `sort=status|name`, `counts=1`), `GET /device-names`; özet `degraded`, `plugins_online`, `top_labels`; olay ve uyarılarda `device_name`
- Panel (app.js): cihaz sayfası sunucuda sayfalı (100, `PAGE`, `STATE_Q`), genel bakış yalnız dikkat isteyen 5 cihaz; seçici sayımları sunucuda; hiçbir sayfa tam listeyi çekmiyor (`S.devices` kalktı, `S.names` önbelleği)
- Test: devices.rs `the_list_sorts_by_status_counts_and_matches_selectors`; panel_shots (240 demo cihaz) hatasız
- Çalıştır: `python3 scripts/fleet_scale.py --devices 10000 --seconds 60 [--panel-full]`
- Ölçüm (x86, 10 000 cihaz, 30 s nabız, panel 5 s): panel turu 32 KB (eski 3,0 MB), nabız p99 7,3 ms (eski 21,8 ms), liste isteği p50 24 ms (eski 129 ms); results/2026-12-09-fleet-panel.json
- Karar: D-156

### faz-22/04-saha-verisi-gecmisi — tamam (816c2ba)
- Ne var: fleet metrics.rs (`Ring`: 288 × f32, 5 dk, zaman örtük; `record_preview`, `preview_view`, `preview_keys`, `PREVIEW_KEYS` = 8); `GET /devices/<id>/preview?plugin=&key=&span=`; cihaz görünümünde `preview_history`; demo 24 sa doldurur
- Panel: Live data hücresine tıklayınca grafik (`liveChart`, `liveLabel`; seriesChart'a `fit`, `gap`, `tick`, `empty` seçenekleri)
- Yalnız eklentinin yeniden yazdığı değer kaydedilir (`time` değişmezse nokta yok)
- Test: metrics `field_data_keeps_new_values_five_minutes_apart`, `field_data_keys_are_bounded`; devices `a_heartbeat_preview_is_kept_cleaned` genişledi; görüntü results/panel/2026-12-09-dark-device-history.png
- Ölçüm (x86 musl, 10 000 cihaz): önizlemesiz 62 MB; 8 anahtar geçmişi 211 MB (+149 MB); 16 anahtar 350 MB idi → 8'e indirildi; nabız p99 8,2 ms. results/2026-12-09-fleet-field-history.json
- Karar: D-157

### faz-22/05-yedekleme — tamam (995aa3e)
- Ne var: fleet backup.rs (`create`, `restore`, `FORMAT`, `INFO`), store.rs `backup_members` (kilit altında bellekteki kayıtlar, olay günlükleri, sunucu anahtarı), `GET /api/v1/backup` (admin); CLI `admin backup -o F (--url|--data)`, `admin restore F --data DIR`; edgeslotd `package::{write_archive, read_archive}`, `lockfile::try_lock`; `serve` veri klasörünü kilitler
- Biçim: ustar + SHA256SUMS; tür başına tek `records/<kind>.json` (4096 üye sınırı yüzünden); daha yeni biçim/sürüm reddedilir; geri yükleme yalnız boş klasöre, sayılar karşılaştırılır
- Test: backup.rs iki birim testi; tests/serve.rs `a_running_server_is_backed_up_and_restored`; edgeslot-tool tests/fleet.rs `an_agent_reports_to_a_server_restored_from_a_backup` (gerçek ajan, yeniden kayıtsız imzalı nabız + imzalı config)
- Karar: D-159, D-160
- Ek düzeltme (check'i kıran `sdks` takılmasının kökü): Python SDK bekleyen sayacını atomik olmayan oku-yaz ile değiştiriyordu, C abonesinin artışı kayboluyor ve C 3600 s uyuyordu. Python artık `FUTEX_WAKE_OP` ile atomik; C ve Rust aboneleri en çok 1 s uyuyup yeniden bakıyor (ring.rs `a_miscounted_waiter_still_gets_the_record`); PROTOCOL.md güncellendi. Kötü niyetli eklenti sayacı bozarsa artık yalnız gecikme olur (06 güvenlik adımında da not edilecek)
- Açık: token CLI'ya argümanla değil `$EDGESLOT_FLEET_TOKEN` ile verilir (ps'de görünmesin)

### faz-22/06-guvenlik-calisma-zamani — tamam (6749752)
- Ne var: docs/SECURITY.md (tehdit modeli, bulgu tablosu R1–R6); bus.rs halka memfd `fchmod 0400`; supervisor.rs `ROOT_IDS`, `Slot.ids`, `give_tree`, `write_work_file`; testee `ring-reopen`, `proc-peek`; scripts/audit_deps.py
- Bulgular: R1 yüksek (abone halkayı /proc'tan yazılabilir açıyordu), R2 yüksek (kökte tüm eklentiler `nobody`: Landlock'suz kartta birbirinin aygıt fd'lerine erişim), R3 orta (iş klasöründe FIFO çalışma zamanını kilitliyordu) — üçü düzeltildi + regresyon testi; R5 düşük (serde_json 1.0.157); R6 orta kabul (kök değil + subuid yok)
- Sonraki adımın kullanacağı: SECURITY.md'ye "Audit faz-22/07" bölümü eklenir; `python3 -I scripts/audit_deps.py Cargo.lock <advisory-db>`
- Çalıştır: `cargo test -p edgeslotd --test sandbox`
- Ölçüm: yok (x86 bulut konteyneri; kartta Landlock durumu ölçülmedi)
- Karar: D-161 (D-024'ün yerine)
- Açık: `cargo audit` kurulu değil, yerine çevrimdışı RustSec eşlemesi (results/2026-12-09-dep-audit.json); eski kurulumlarda eklenti id'si değişir, iş klasörü ilk açılışta devredilir

### faz-22/07-guvenlik-filo — tamam (f95c00d)
- Ne var: http.rs engellemesiz okuyucu (`serve`, `ready`, `work`, `MAX_OPEN`, `REQUEST_DEADLINE`, `MAX_BUFFERED`, `MAX_PARKED_PER_KEY`, panik → 500); store.rs `reload` (kilit altında, `RELOAD_EVERY`); alerts.rs `check_target`, `serve --allow-local-webhooks`; tests/fuzz.rs; scripts/panel_xss_check.{py,js} (check'te, Node+Playwright varsa); SECURITY.md F1–F6
- Bulgular: F1 yüksek (yavaş istemciler kimliksiz sunucuyu durduruyordu), F2 orta (bilinmeyen token her istekte diskten yükleme + iptali geri getirebilen yarış), F3 orta (webhook SSRF), F4/F5 düşük — düzeltildi + test; F6 düşük kabul (giriş sınırı hesap başına değil)
- Sonraki adımın kullanacağı: kapı güvenlik regresyonları: `cargo test -p edgeslot-fleet --test fuzz`, `python3 scripts/panel_xss_check.py`, `cargo test -p edgeslotd --test sandbox`
- Çalıştır: `python3 scripts/panel_xss_check.py`
- Ölçüm: 4 yavaş istemci/2 işçi normal istek 29 s → 50 yavaş istemciyle 0.0 s; 10 000 cihaz nabız p99 2.0 ms (x86, results/2026-12-10-fleet-slowloris.json)
- Karar: D-162, D-163
- Açık: DNS rebinding (kontrol ile bağlantı arası) artık risk olarak yazıldı; kapı 20/21 betiklerine `--allow-local-webhooks` eklendi

### faz-22/08-faz22-kapisi — tamam (bu commit)
- Ne var: scripts/gate_faz22.py (live, instant, history, backup, slowloris, scale, security, units, size); results/2026-12-10-gate-faz22.json; rapor docs/reports/2026-12-10-faz-22-faz-sonu.md; docs/steps/faz-23/01–06
- Sonraki adımın kullanacağı: dist.rs ikili dağıtımı, fleet.rs nabız yanıtı, rollouts.rs dalgaları
- Çalıştır: `python3 scripts/gate_faz22.py --out results/<tarih>-gate-faz22.json` (`--quick`: ölçek/test yok)
- Ölçüm (x86): 300 s nabızda yeniden başlatma 1,9 s; 10 000 cihaz + 1000 bekleyen + 8 önizleme p99 11,9 ms, panel 32 KB/5 s, RSS 214 MB; yedek→geri yükleme sonrası ajan 1 s; 50 yavaş istemcide istek 0,24 s
- Karar: D-164 (devam; Faz 23). Kapıda faz-22 history dosyasının 07'de kesilen başı geri kondu; D-024 arşive taşındı
- Açık: bağımlılık denetimi elle (advisory-db); kart ölçülmedi

## Faz 22

**Anlık kanal ve büyük filo: cihaza saniyeler içinde ulaşan istekler, yeni konulu eklentinin yeniden başlatmasız kurulumu, 10 000 cihazda hafif panel, saha verisi geçmişi, yedekleme (kapı kararı: devam, D-153). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-anlik-kanal](steps/faz-22/01-anlik-kanal.md) | tamam | (7556314) |
| [02-canli-konu](steps/faz-22/02-canli-konu.md) | tamam | (68b3e8b) |
| [03-buyuk-filo-paneli](steps/faz-22/03-buyuk-filo-paneli.md) | tamam | (1354400) |
| [04-saha-verisi-gecmisi](steps/faz-22/04-saha-verisi-gecmisi.md) | tamam | (816c2ba) |
| [05-yedekleme](steps/faz-22/05-yedekleme.md) | tamam | (995aa3e) |
| [06-guvenlik-calisma-zamani](steps/faz-22/06-guvenlik-calisma-zamani.md) | tamam | (6749752) |
| [07-guvenlik-filo](steps/faz-22/07-guvenlik-filo.md) | tamam | (f95c00d) |
| [08-faz22-kapisi](steps/faz-22/08-faz22-kapisi.md) | tamam | (bu commit) |
