# Faz 27 — devir notları (arşiv)

### faz-27/01-kilit-parcalari — tamam (f395593)
- Ne var: fleet history.rs `CHUNK` 256 → 32; metrics.rs `encode` kilit altında yalnız parçanın kopyası (`Series`/`Field`/`Ring` Clone), kodlama kilit dışında; examples/history_size.rs `by_chunk` (parça boyutuna göre kilit ve süre)
- Sonraki adımın kullanacağı: yok
- Çalıştır: `python3 scripts/history_load.py --seconds 180 --trials normal`
- Ölçüm (x86, 10k cihaz, 10 s'de bir yazım, aynı koşu): p99 sessiz 1,43 / idle 1,75 / normal 1,42 ms (önce 10,6 ms); en kötü 42 ms (önce 373); kilit tutma 0,24 ms (yalıtık); kodlama ~%30 uzun
- Karar: yok
- Açık: anlık görüntü sırasında bellek tepesi ~2 × 294 MB (örneklemede 1,13 GB, bitişte 567 MB; yeni değil, artık görülüyor); varsayılan 300 s ayrı ölçülmedi

