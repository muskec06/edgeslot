# 03 — Bildirim bağlantıları ve biçimleri

**Amaç:** Uyarı bildirimi doğrudan ilgili panel sayfasına götürsün; Slack ve Teams'te düzgün görünsün.

**Oku:** crates/edgeslot-fleet/src/alerts.rs (enqueue, post), main.rs (serve bayrakları).

**Yapılacaklar**
- `serve --public-url https://...`: bildirimlere cihaz/dağıtım/config bağlantısı; panelde "Bağlantı yok" uyarısı ayarlı değilse.
- Hedef biçimi: `generic` (mevcut JSON), `slack` (text + bağlantı), `teams` (MessageCard); kural hedefinde seçilir.
- "Test bildirimi gönder" düğmesi (kural başına).

**Kapsam dışı:** e-posta/SMS (dış hizmet kararı kullanıcıda), OAuth'lu Slack uygulaması.

**Bitti sayılır:** Yerel alıcıya üç biçim ulaşır (birim testi); panel görüntüsü.
