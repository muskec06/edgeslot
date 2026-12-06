# 05 — `--mounts` ile veri klasörleri kendi yolunda

**Amaç:** Volume ve config'te geçen veri klasörleri hâlâ `vol/...` diye yeniden yazılıyor; `--mounts` ile
bunlar da iş klasöründen kendi yollarına (`work`) bağlansın, argüman/config yazımı kalksın.

**Oku:** import.rs (`config_paths`, `relocate`, `image_mounts`); D-098, D-105.

**Yapılacaklar**
- `--mounts` varken volume'lar `[[mount]] work = "vol/<yol>"`; `--init` argümanları değişmeden.
- import_batch ve postgres_check `--mounts` ile yeniden ölç.

**Bitti sayılır:** postgres ve influxdb `--mounts` ile yol yazımı olmadan çalışıyor; sayılar results/'ta.

**Kapsam dışı:** Kök olmayan yolun subuid işi (04).
