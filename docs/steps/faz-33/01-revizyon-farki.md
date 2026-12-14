# 01 — Yapılandırma revizyon farkı

**Amaç:** Kademeli yayın (faz-32/01) bir revizyonu durdurabiliyor ama operatör "bu revizyonda ne değişti?" sorusunu panelde göremiyor; geri alma kararı ve onay (iki kişi onayı) ham metne bakarak veriliyor.

**Oku:** crates/edgeslot-fleet/src/configs.rs (`Revision`, `config_view`, `config_preview`), web/app.js (yapılandırma sayfası).

**Yapılacaklar**
- `GET configs/<id>/diff?from=N&to=M` (varsayılan: son iki revizyon): satır bazında birleşik fark (yalnız standart kütüphane; basit LCS, büyük dosyada sınır ve "fark çok büyük" yanıtı).
- Etiket değişkenli sette `device=<id>` ile cihaz için doldurulmuş iki metnin farkı.
- Onay bekleyen revizyonda onaylayan farkı görür (önceki revizyona göre).
- Panel: revizyon listesinde "fark" görünümü (+/− satırlar, tema uyumlu), geri alma düğmesinin yanında.
- Kapsamlı kullanıcı yalnız kapsamındaki setleri görür (mevcut kural).
- Test: iki revizyon farkı, cihaz için doldurulmuş fark, sınır üstü yanıt.

**Kapsam dışı:** Üç yönlü birleştirme, revizyonlar arası düzenleme.

**Bitti sayılır:** Testler yeşil; panelde fark ekran görüntüsü (results/panel/).
