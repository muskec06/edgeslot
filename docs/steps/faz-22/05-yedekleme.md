# 05 — Yedekleme ve geri yükleme

**Amaç:** Operatör filo sunucusunu çalışırken tutarlı biçimde yedekleyip başka makinede geri yükleyebilsin.

**Oku:** crates/edgeslot-fleet/src/store.rs (dosya düzeni, olay günlüğü), main.rs (admin komutları), docs/FLEET.md "State".

**Yapılacaklar**
- `edgeslot-fleet admin backup --data DIR -o file.tar` (çalışan sunucu kilidi altında anlık görüntü; sunucu anahtarı dahil, uyarıyla) ve `admin restore`.
- Sürüm alanı: daha yeni sürümün yedeği eskiye yüklenmez.
- Kapı denemesi: yedek → yeni veri klasörü → sunucu → cihazlar yeniden kayıt olmadan bağlanır.

**Kapsam dışı:** Bulut depolamaya otomatik yükleme (dış hizmet kararı kullanıcıda).

**Bitti sayılır:** Çalışırken alınan yedekten açılan sunucuya gerçek ajan imzalı nabızla bağlanır (x86).
