# 05 — Kalıcı saha verisi geçmişi

**Amaç:** Sunucu yeniden başlayınca saha verisi ve metrik geçmişi kaybolmasın (D-157 yalnız bellekteydi).

**Oku:** crates/edgeslot-fleet/src/metrics.rs, devices.rs (preview halkaları), store.rs (anlık görüntü), backup.rs.

**Yapılacaklar**
- Halkalar 5 dakikada bir ve kapanışta tek ikili dosyaya yazılır (biçim sürümü, sağlama); açılışta okunur, bozuksa yok sayılıp günlüğe yazılır.
- Yedeğe dahil (isteğe bağlı bayrak `--no-history` ile hariç).
- `GET /devices/<id>/preview?...&format=csv` (24 saatlik dışa aktarma).

**Kapsam dışı:** Zaman serisi veritabanı, 24 saatten uzun saklama.

**Bitti sayılır:** Yeniden başlatma testi; 10 000 cihaz × 8 anahtar dosya boyutu ve yazma süresi (x86).
