# Faz 22 devir notları

### faz-22/01-anlik-kanal — tamam (7556314)
- Ne var: http.rs Parker/Park (bağlantı iş parçacığısız bekler; wake, wake_all, expire, kuşak sayacı); store.rs on_put kancası (devices → wake(id), configs → wake_all); devices.rs `POST /devices/<id>/wait` (imzalı, ≤25 s); eylem/günlük izleme uyandırır; ajan nabız arasında bekler, uyanınca tur (en çok 2 s'de bir), kurulumdan sonra hemen bildirir; fleet_load `--waiters`; servis LimitNOFILE=65536
- Sonraki adımın kullanacağı: `app.parker.wake(id)` / `wake_all()`; yeni "iş var" koşulu `wait()`'e
- Çalıştır: `cargo test -p edgeslot-tool --test fleet a_waiting_agent` ve `cargo test -p edgeslot-fleet --lib parked_connections`
- Ölçüm (x86): gerçek edgeslotd + ajan, 300 s nabız: yeniden başlatma 0,55 s (done 0,66 s); 5000 cihazın hepsi beklerken nabız p99 8 ms, RSS 47 MB, hata yok (results/2026-12-09-fleet-wait.json); kart ölçülmedi
- Karar: D-154
- Açık/sorun: ters vekil okuma zaman aşımı > 25 s olmalı (belgelendi); kurulumdan önceki nabızda eklenti görünmüyordu (düzeltildi: kurulumdan sonra hemen bildirim)
