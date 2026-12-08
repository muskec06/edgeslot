# 04a — Uzaktan yapılandırma (sunucu, ajan, çalışma zamanı)

**Amaç:** Eklenti yapılandırmasını sunucudan cihaz gruplarına sürümlü ve imzalı göndermek, geri alabilmek.

**Oku:** crates/edgeslotd/src/manifest.rs (config bağları), crates/edgeslot-tool/src/agent.rs.

**Yapılacaklar**
- Kayıt `ConfigSet`: eklenti, seçici, dosya içeriği, sürüm; geçmişi saklanır; fark görünümü.
- Sunucu anahtarı: `edgeslot-fleet` kendi Ed25519 anahtarını üretir; kayıt yanıtı açık anahtarı verir, ajan saklar (ilk kullanımda güven) ve config'i doğrular.
- Nabız yanıtı config sürümü + özeti taşır; ajan değişince çeker, doğrular, eklentinin config yoluna atomik yazar, eklentiyi yeniden başlattırır; sonucu sonraki nabızda bildirir (uygulandı/başarısız).

**Bitti sayılır:** Uçtan uca test (ajan + sunucu): config ulaşır, kötü imza reddedilir, geri alma çalışır.

**Bölündü (oturum sığmadı):** panel Config sayfası → 04b-panel-config.md.
