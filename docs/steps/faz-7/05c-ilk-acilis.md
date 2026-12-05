# 05c — İlk açılış (giriş betiğinin yaptığı bir kerelik iş)

**Amaç:** postgres paketi değişikliksiz çalışıyor ama boş veri klasörünü imajın giriş betiği
dolduruyordu (initdb, soket dizini, parola/erişim). 05b bunu `scripts/postgres_check.py` içinde
imajın initdb'siyle elle yaptı. Aynı kalıp (boşsa bir kez hazırla) influxdb, mosquitto parolası gibi imajlarda da var.

**Oku:** docs/MANIFEST.md (`work_dirs`, `exec_files`); D-094, D-095; scripts/postgres_check.py.

**Yapılacaklar**
- Seçenekleri karşılaştır: manifestte `init` (işaret dosyası yoksa ana programdan önce bir kez koşan
  komut, aynı sandbox), import'un imajdaki yardımcı programı (initdb) paketlemesi; giriş betiğindeki
  ortam değişkeni kurallarının (POSTGRES_PASSWORD) nasıl taşınacağı — parola/gizli bilgi bir ürün kararıysa sor.
- postgres: `postgres_check.py` initdb'siz geçmeli.

**Bitti sayılır:** postgres boş veri klasörüyle ilk açılışta hazırlanıp 5432'de SQL'e cevap veriyor; karar DECISIONS'ta.

**Kapsam dışı:** giriş betiklerinin genel çevirisi; glibc < 2.33.
