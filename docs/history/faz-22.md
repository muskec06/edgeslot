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
