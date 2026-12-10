# 01 — Güvenlik denetimi 2: uç taraf (edgeslotd + ajan)

**Amaç:** faz-22/06 denetiminden sonra uca eklenen her şeyi saldırgan gözüyle incelemek; bulunan açıkları düzeltmek.

**Oku:** docs/SECURITY.md (faz-22/06 bölümü), crates/edgeslotd/src/{selfupdate.rs, supervisor.rs (sandbox_for)}, crates/edgeslot-tool/src/{agent.rs, fleet.rs (apply_configs, eylemler, log akışı)}.

**Yapılacaklar**
- Ajanın kendini güncellemesi ve `--runtime-root` slotu (faz-23/01): slot dizini ve `current` bağının sahibi ve izinleri, denemedeki sürümün geri alınması, yarıda kesilen kurulum, aynı anda iki ajan.
- Ajanın yerel dosyaları: cihaz anahtarı (0600), önbellek (`fleet-device`, `fleet-server.pub`, `fleet-configs.json`), durum dizini; eklentinin bunlara erişip erişemediği; sembolik bağ ve FIFO tuzakları.
- Uzaktan yapılandırma: `apply_configs` eklentinin yazabildiği bir yola, bir bağın üzerinden yazabiliyor mu? `CONFIG_STAMP` ve yeniden başlatma döngüsü.
- Sunucudan gelen yanıt: nabız yanıtı, eylemler ve log isteği kötü niyetli bir sunucudan geldiğinde ajan neyi yapar (boyut, eylem türleri, yol adları); ajan tarafı için bulanık test (fuzz).
- Her bulgu için önem, düzeltme ve regresyon testi ya da gerekçeli kabul (DECISIONS). SECURITY.md'ye "Audit faz-25/01" bölümü eklenir.

**Kapsam dışı:** Kart üzerinde fiziksel saldırı (D-049), dış sızma testi.

**Bitti sayılır:** Bulgu tablosu SECURITY.md'de; kritik ya da yüksek bulgu açık kalmaz; yeni regresyon testleri check'te koşar.
