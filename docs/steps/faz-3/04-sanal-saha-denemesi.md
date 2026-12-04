# 04 — Sanal saha denemesi (uzun koşu)

**Amaç:** "Kendi saha toplayıcımızda deneme"nin kart yokken (D-049) karşılığı: gerçekçi yükte
uzun süre, güncellemeler ve arızalarla.

**Oku:** scripts/soak.py, gate-faz1/gate-faz2.

**Yapılacaklar**
- armv7 VM'de (128 MB) ≥6 saat: Modbus simülatörü → okuyucu → MQTT köprüsü; arada rastgele eklenti
  çökmesi, broker/cihaz kesintisi, eklenti ve çalışma zamanı güncellemesi (iyi ve kötü sürüm).
- Ölçüm: RSS/fd eğilimi, veri kaybı, geri alma sayısı; sonuç results/ altına ("emülasyon").
- Gerçek sahada deneme isteğe bağlı [KART] alt adımı olarak kalır (kullanıcı cihaz verirse).

**Bitti sayılır:** Sızıntı yok, kayıp yalnız belgelenen kesintilerde; sonuç repoda.

**Kapsam dışı:** Gerçek sahadaki cihaza yazma (kullanıcının açık onayı gerekir).
