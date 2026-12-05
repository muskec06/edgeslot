# 03 — `edgeslot import --try`: kısa deneme ve öneri

**Amaç:** Kalan imajların çoğu bir seçenekle çalışıyor (node-exporter `--read /sys --read /proc`,
promtail `--net open`, influxdb ev klasörü, vector/telegraf config). Import paketi kısa süre sandbox'ta
çalıştırıp hataları (EACCES yolu, EPERM soket, bulunamayan dosya) seçenek önerisine çevirebilir.

**Oku:** scripts/import_batch.py; import.rs notları; sandbox.rs.

**Yapılacaklar**
- `--try <saniye>`: edgeslotd'yi geçici kökle çalıştır, plugin.log + seccomp/Landlock reddi → öneri listesi.
- Önerilerin otomatik uygulanmadığını, yalnız yazıldığını koru (yetki kullanıcıda).

**Bitti sayılır:** Kalan imajların en az 4'ünde doğru öneri; ölçüm results/'ta.

**Kapsam dışı:** Önerileri sormadan uygulamak.
