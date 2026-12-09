# 06 — Güvenlik denetimi: çalışma zamanı ve paket zinciri

**Amaç:** edgeslotd, eklenti yalıtımı ve paket/güncelleme zinciri için yazılı tehdit modeli ve saldırgan gözüyle inceleme; bulunan açıklar düzeltilir.

**Oku:** docs/PROJECT.md (yalıtım bölümü, grep), crates/edgeslotd/src/{control.rs, supervisor.rs (spawn_plugin, sandbox_for, private_dev_mounts), sandbox.rs, manifest.rs, devices.rs, selfupdate.rs}, crates/edgeslot-tool (install, package, index, agent imza doğrulama).

**Yapılacaklar**
- docs/SECURITY.md: varlıklar (cihaz anahtarı, aygıtlar, sahadaki ekipman), saldırganlar (kötü niyetli eklenti, ele geçirilmiş depo/filo sunucusu, yerel ağ), güven sınırları, kapsam dışı.
- Denetim listesi ve sonuçları: manifest dışı kaynak/aygıt erişimi, /dev ve dosya sistemi kaçışı, kontrol soketi mesajlarının sınırları (boyut, fd sayısı), halka tamponu bozan yayıncının okuyucuları çökertememesi, paket açma (yol geçişi, sembolik bağ, izinler), imza/indeks doğrulaması ve sürüm geri alma (downgrade), önizleme/log dosyası okuma (sembolik bağ, boyut), kendini güncelleme, `cargo audit` (çevrimdışı veritabanı yoksa "yapılmadı" yazılır).
- Her bulgu: önem (kritik/yüksek/orta/düşük), düzeltme + regresyon testi ya da gerekçeli kabul (DECISIONS).

**Kapsam dışı:** Dış sızma testi hizmeti, kart üzerinde fiziksel saldırılar (kart yok, D-049).

**Bitti sayılır:** SECURITY.md'de tehdit modeli ve bulgu tablosu; kritik/yüksek bulgu açık kalmaz; check yeşil.
