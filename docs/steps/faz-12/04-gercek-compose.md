# 04 — Gerçek compose dosyaları

**Amaç:** import-compose yalnız kendi edge-stack'imizle sınandı. Sahada yaygın 3 açık compose dosyası
(ör. Node-RED + mosquitto, Grafana + InfluxDB, Home Assistant benzeri hafif bir yığın) neyi aktarıyor, ne not düşüyor.

**Oku:** compose.rs; scripts/compose_check.py; D-108, D-112.

**Yapılacaklar**
- scripts/compose_survey.py: dosyaları içe aktar, kur, çalıştır; servis başına sonuç (serves/crashes/import) ve notlar.
- En sık düşme nedenini (YAML alt kümesi, imaj türü, env) say; küçük düzeltmeleri bu adımda yap, büyükleri sonraki faza yaz.

**Bitti sayılır:** 3 dosyanın sonucu results/'ta; servislerin çoğunluğu çalışıyor ya da nedeni yazılı.

**Kapsam dışı:** build bölümü, compose ağları.
