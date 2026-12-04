# 05 — Çalışma zamanının kendi güncellemesi

**Amaç:** edgeslotd ikilisi de güvenle güncellensin; eklentiler gereksiz yere durmasın.

**Oku:** crates/edgeslotd/src/main.rs; 03/04.

**Yapılacaklar**
- A/B ikili (`edgeslotd.new` → doğrulama → `rename`), systemd veya kendi yeniden başlatması.
- Mümkünse eklentiler çalışırken devir (denetim soketi ve halka fd'leri yeni sürece geçer);
  olmuyorsa ölçülen kesinti süresi belgelenir.
- Yeni ikili açılışta başarısız → eskisine dönüş testi.

**Bitti sayılır:** Güncelleme ve geri dönüş testli; kesinti süresi ölçülü (VM, "emülasyon").

**Kapsam dışı:** Uzaktan tetikleme (Faz 4).
