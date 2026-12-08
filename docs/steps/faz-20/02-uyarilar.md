# 02 — Uyarılar

**Amaç:** Sorun olduğunda operatör panele bakmadan haberdar olsun.

**Oku:** crates/edgeslot-fleet/src/devices.rs (tick, problems), rollouts.rs (halt).

**Yapılacaklar**
- Kayıt `AlertRule`: tür (`device.offline` N dakikadan uzun, `plugin.problem`, `rollout.halted`, `config.failed`), seçici, hedefler.
- Hedef: genel webhook (HTTP POST JSON; Slack/Teams uyumlu `text` alanı). Giden HTTP std ile (edgeslot-tool http istemcisi); https için ters vekil/yerel aktarıcı notu. Yeniden deneme + üstel bekleme; teslim sonucu olay olarak.
- Uyarı durumu: açık/kapandı (cihaz geri gelince kapanır), tekrar bildirimi bastırma.
- Panel: üst çubukta açık uyarı sayısı, "Alerts" sayfası (kurallar, açık uyarılar, geçmiş).

**Kapsam dışı:** e-posta/SMS (dış hizmet kararı kullanıcıda).

**Bitti sayılır:** Test sunucusuna webhook ulaşır; açılıp kapanır; panel görüntüsü.
