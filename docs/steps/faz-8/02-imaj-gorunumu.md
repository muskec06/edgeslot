# 02 — İmaj yolları eklentinin görünümünde (bağlama)

**Amaç:** Derlenmiş mutlak yollar (nginx `/etc/nginx/nginx.conf`, `/var/log/nginx`; postgres
`/run/postgresql`) bugün yeniden yazma ya da argümanla aşılıyor. Kök çalışma zamanı zaten özel bağlama
ad alanı açıyor (/dev); paket dosyaları ve iş klasörü alt klasörleri imajdaki yollarına bağlanabilir.

**Oku:** supervisor.rs (`private_dev`, `ChildSetup`), sandbox.rs (Landlock kuralları); D-091, D-094, D-095.

**Yapılacaklar**
- Manifestte `[[mount]]` (paket/iş klasörü yolu → mutlak hedef, salt okunur/yazılır) ya da eşdeğeri; hedef
  yoksa ad alanında oluşturma (tmpfs üstü), Landlock kuralının bağlama köküne verilmesi; kök değilse açık hata.
- Import: config yolu yeniden yazmak yerine bağlama (seçenek olarak ölç); nginx değişikliksiz çalışmalı.

**Bitti sayılır:** nginx ve postgres (soket dizini ayarı olmadan) değişikliksiz; import_batch ≥ 12/20; karar DECISIONS'ta.

**Kapsam dışı:** Kök olmayan çalışma zamanında bağlama.
