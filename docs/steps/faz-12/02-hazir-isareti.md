# 02 — Güvenilir hazır işareti

**Amaç:** import `ready_port`'u imajın ilk TCP portundan yazıyor; program o portu hiç açmıyorsa
(telegraf 8094) ona `after` ile bağlı eklenti sonsuza dek bekler (Faz 11/02 notu).

**Oku:** supervisor.rs (`deps_ready`, `slot_ready`); import.rs `ready_port` yazımı; D-107, D-112.

**Yapılacaklar**
- Bekleme üst sınırı: bağımlılık N saniyede hazır olmazsa uyarı + başlat (manifestte `after_timeout`, varsayılan makul).
- `--try` koşusunda açılmayan port `ready_port` yazılmasın (ya da not); compose'ta healthcheck yoksa ve port açılmadıysa `ready_port` yok.
- Run dosyasında "waiting for X (Ns)" ayrıntısı.

**Bitti sayılır:** telegraf'a bağlı bir eklenti üst sınırda başlıyor; test + ölçüm (x86).

**Kapsam dışı:** Zincirleme yeniden başlatma (D-107 ilkesi).
