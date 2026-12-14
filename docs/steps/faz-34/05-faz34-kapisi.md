# 05 — Faz 34 kapısı (yayın kararı)

**Amaç:** Yayına hazırlığı uçtan uca sınamak: `scripts/gate_faz34.py`; geçerse yayın (D-215).

**Yapılacaklar**
- Kontroller: dist/'ten sunucu kurulumu (01), eski veri klasöründen yükseltme ve ret (02), güvenlik taraması (03), belgelerdeki ilk kurulum (04); önceki kapıların kontrolleri.
- Kullanıcıya sorulur (D-215): lisans türü (tescilli kalır mı, açık kaynak mı; D-101) ve ad/marka çakışması araması sonucu.
- Yanıta göre: etiket + GitHub Release (imzalı dist/), ya da yayın ertelenir ve nedeni yazılır.
- results/<tarih>-gate-faz34.json, faz sonu raporu, Faz 35 adım dosyaları, STATUS.

**Bitti sayılır:** Kapı geçer; yayın kararı kullanıcı yanıtıyla yazılır.
