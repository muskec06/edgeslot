# 03 — Giriş betiği kurulumu (influxdb 2.7 örneği)

**Amaç:** influxdb 2.7 kurulumunu (DOCKER_INFLUXDB_INIT_*) ve varsayılan yollarını atılan giriş betiği yapıyor;
paket HOME=/nonexistent ile çöküyor (Faz 12/04).

**Oku:** import.rs `script_defaults`, `entry_script_env`; D-114.

**Yapılacaklar**
- Compose'ta betik varsayılanlarını (D-114 çizgisi) `--try` olmadan uygulamanın kuralı: yalnız yol değişkenleri,
  not ile; ya da `[init]` olarak betiğin kurulum kısmı.
- influxdb 2.7 compose servisinin çalışması veya ölçülü neden.

**Bitti sayılır:** influxdb 2.7 compose'ta 8086'da cevap veriyor ya da neden results/'ta.

**Kapsam dışı:** Genel kabuk betiği yorumlayıcısı.
