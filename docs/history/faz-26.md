# Faz 26 devir notları

### faz-26/01-gecmis-yazim-gecikmesi — tamam (af92349)
- Ne var: fleet history.rs `writer_priority(idle)` (SCHED_IDLE; kapanıştaki kayıt öncesi normale), `trial()` (yalnız ölçüm: `EDGESLOT_FLEET_HISTORY_TRIAL`=normal|nosync|dry); main.rs yazıcı iş parçacığı adı "history"; history_load.py `--trials`, `--runs`
- Sonraki adımın kullanacağı: yok
- Çalıştır: `python3 scripts/history_load.py --seconds 180 --trials normal`
- Ölçüm (x86, 10k cihaz, 10 s'de bir yazım, yük üreticiyle aynı 4 CPU): p99 sessiz 1,0 / normal öncelik 24,6 / SCHED_IDLE 10,9 ms; fsync'siz ve yazımsız denemelerde 17–39 ms (kaynak IO değil, CPU payı); en kötü istek 403 ms (anlık görüntü)
- Karar: D-180
- Açık: hedef "≤2× sessiz" tutmadı (kalan ≈ kilit tutma ≤9 ms; CHUNK küçültme denenmedi); ayrıcalıksız sunucu kapanışta normale dönemeyebilir; musl wrapper ENOSYS → doğrudan syscall; tool testleri /tmp/es-agent-* klasörlerini silmiyor (disk 21 GB doldu)
