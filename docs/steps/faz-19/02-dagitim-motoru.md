# 02 — OTA dağıtım motoru

**Amaç:** Bir sürümü etiket seçicisiyle seçilen cihazlara dalgalar halinde dağıtmak; sağlıksızsa otomatik durdurup geri almak.

**Oku:** docs/FLEET.md; crates/edgeslot-fleet/src/devices.rs (heartbeat, pins); docs/DECISIONS.md D-137/D-138.

**Yapılacaklar**
- Kayıt `Rollout`: paket, sürüm, seçici (`site=izmir`), dalgalar (kanarya sayısı/yüzdesi, sonra yüzde adımları), sağlık ölçütü (sürüm çalışıyor, geri alma yok, `soak` süresinde yeniden başlatma ≤ N), hata eşiği.
- Motor (tick içinde): dalgadaki cihazlara pin yazar; nabızlardan sonuçları toplar; dalga sağlıklıysa sonrakine geçer; eşik aşılırsa durur ve dağıtılan cihazları önceki sürüme pinler (otomatik geri alma); olaylar.
- API: oluştur, duraklat, sürdür, iptal, ilerleme (cihaz başına durum).
- Testler: iyi sürüm tüm dalgaları geçer; kötü sürüm kanaryada durur ve geri alınır; çevrimdışı cihaz dalgayı süresiz bekletmez (zaman aşımı → atlandı).

**Bitti sayılır:** Testler yeşil; FLEET.md'de model.

**Kapsam dışı:** Panel sayfası (03).
