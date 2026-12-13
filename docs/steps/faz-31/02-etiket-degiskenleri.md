# 02 — Yapılandırmada etiket değişkenleri

**Amaç:** Sahada aynı eklenti yapılandırması cihazdan cihaza birkaç değerle (Modbus adresi, hat adı) ayrışıyor; bugün her fark ayrı yapılandırma seti demek. Set dosyasında `${label:KEY}` yer tutucusu cihazın etiketiyle doldurulmalı.

**Oku:** crates/edgeslot-fleet/src/configs.rs (`sign_revision`, cihaza gönderim), edgeslotd tarafında config imza doğrulaması (edgeslotd::sign::config_text), docs/FLEET.md "Configuration".

**Yapılacaklar**
- Revizyon içeriğinde `${label:KEY}` (ve `$${` kaçışı); kaydederken söz dizimi kontrolü.
- Cihaza giden metin cihaz başına doldurulur ve sunucu anahtarıyla cihaz başına imzalanır (imzalı metin = cihazın gördüğü metin; ajan değişmeden doğrular). İmza önbelleği: (revizyon, etiket özeti) başına.
- Etiketi eksik cihaz: yapılandırma o cihaza gönderilmez, durumu `missing_label:KEY` (panelde görünür, uyarı türü).
- Etiket değişince doldurulan metin değişir → cihaz yeni metni alır (yeni revizyon gerekmez), olay kaydına yazılır.
- Panel düzenleyicide önizleme: bir cihaz seç, doldurulmuş metni gör.
- Test: iki sahaya iki farklı metin, imzalar ajan doğrulamasından geçer; eksik etiket; kaçış.

**Kapsam dışı:** Koşullu bloklar/şablon dili, cihaz başına gizli değerler.

**Bitti sayılır:** Testler yeşil; gerçek edgeslotd + ajanla iki cihaza farklı doldurulmuş yapılandırma uygulanır (x86).
