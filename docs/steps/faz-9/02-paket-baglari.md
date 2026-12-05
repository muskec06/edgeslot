# 02 — Pakette sembolik bağlar (nginx günlükleri stdout'a)

**Amaç:** Paket biçimi bağ taşımıyor; nginx'in `/var/log/nginx/*.log -> /dev/stdout` bağları düşüyor,
günlükler iş klasöründe sınırsız büyüyor; `/etc/nginx/modules` bağı da düşüyor.

**Oku:** package.rs (`pack`, `extract_into`, `check_path`); import.rs (`copy_tree`, `image_mounts`); D-098.

**Yapılacaklar**
- Manifestte imzalı bağ listesi (ya da `[[mount]]` için `link = "/dev/stdout"`); hedefler paket içi ya da
  izinli mutlak yollar (/dev/stdout, /dev/stderr, /proc/self/fd/*); tar bağları imzasız olduğundan kabul edilmez.
- Import: imaj klasöründeki bağları taşı; nginx günlükleri eklenti günlüğüne düşsün.

**Bitti sayılır:** nginx erişim günlüğü plugin.log'da; bağ kaçışı (../, mutlak dış yol) testle reddediliyor.

**Kapsam dışı:** Bağların kartta ölçümü.
