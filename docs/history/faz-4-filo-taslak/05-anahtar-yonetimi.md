# 05 — İmza anahtarı dağıtımı ve iptali

**Amaç:** Güven klasörünü uzaktan yönetmek; ele geçen anahtarı iptal edebilmek.

**Oku:** docs/PACKAGE.md ("Distributing and revoking keys is not part of the runtime yet"), D-059.

**Yapılacaklar**
- Anahtar ekleme/iptal kaydı: mevcut güvenilen anahtarla imzalı liste; cihaz yalnızca imzası doğru listeyi uygular.
- İptal edilen anahtarla imzalı paket kurulmaz; kurulu olan için politika (uyar / kaldırma) DECISIONS'a.
- Kilitlenmeye karşı: son geçerli listeyi geri alma yolu, testli.

**Bitti sayılır:** Sanal filoda anahtar döndürme ve iptal uçtan uca; yanlış imzalı liste reddediliyor.

**Kapsam dışı:** Donanım güvenlik modülü (TPM/secure element) entegrasyonu.
