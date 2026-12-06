# 05 — Kalan imajlar: config yardımı

**Amaç:** telegraf (çıktısız config), fluent-bit (HTTP portu kapalı), edgex (secret store) yalnız tavsiye
alıyor (faz-8/03). `import --config <dosya>` ile paketteki config'i değiştirmek ve `--try` önerisini
seçeneğe çevirmek.

**Oku:** import.rs (`default_config`, `carry_files`); trial.rs (`suggest`).

**Yapılacaklar**
- `--config <yerel dosya>[:<imajdaki yol>]`: config'i paketle, yolunu argümana yaz.
- `--try` önerisi bu seçeneği adıyla gösterir; import_try.py ile ölç.

**Bitti sayılır:** telegraf ve fluent-bit, verilen config ile import_try'da çalışıyor.

**Kapsam dışı:** Config dosyası üretmek (operatör verir).

**Ek (faz-9/02'den):** `--mounts` ile nginx'in `root /usr/share/nginx/html` yolu `.slot/files/...` göreli
yazılıyor; nginx göreli yolu kendi önekine (/etc/nginx) göre çözdüğü için 404. Ya bu yollar da mount
olsun (`/usr/share/<program>`) ya da göreli yazım önekli programlarda mutlak olsun; nginx_log_check.py 200 görmeli.
