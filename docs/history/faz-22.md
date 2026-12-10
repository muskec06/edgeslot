

### faz-22/04-saha-verisi-gecmisi — tamam (816c2ba)
- Ne var: fleet metrics.rs (`Ring`: 288 × f32, 5 dk, zaman örtük; `record_preview`, `preview_view`, `preview_keys`, `PREVIEW_KEYS` = 8); `GET /devices/<id>/preview?plugin=&key=&span=`; cihaz görünümünde `preview_history`; demo 24 sa doldurur
- Panel: Live data hücresine tıklayınca grafik (`liveChart`, `liveLabel`; seriesChart'a `fit`, `gap`, `tick`, `empty` seçenekleri)
- Yalnız eklentinin yeniden yazdığı değer kaydedilir (`time` değişmezse nokta yok)
- Test: metrics `field_data_keeps_new_values_five_minutes_apart`, `field_data_keys_are_bounded`; devices `a_heartbeat_preview_is_kept_cleaned` genişledi; görüntü results/panel/2026-12-09-dark-device-history.png
- Ölçüm (x86 musl, 10 000 cihaz): önizlemesiz 62 MB; 8 anahtar geçmişi 211 MB (+149 MB); 16 anahtar 350 MB idi → 8'e indirildi; nabız p99 8,2 ms. results/2026-12-09-fleet-field-history.json
- Karar: D-157
