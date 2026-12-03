# 05 — C ve Python SDK

**Amaç:** Rust bilmeyen eklenti yazarının da kullanabilmesi.

**Oku:** crates/edgeslot-proto mesaj tanımları.

**Yapılacaklar**
- Tek başlıklı C kitaplığı (bağla, yayınla, al, geçirilen fd'yi al); örnek C eklentisi.
- Python sarmalayıcı (yalnız standart kitaplık: socket, mmap); örnek Python eklentisi.
- Protokol belgesi `docs/PROTOCOL.md` (≤80 satır): üçüncü bir dilde yazmak için yeterli.
- Testler: Rust yayıncı ↔ C abone ↔ Python abone aynı konuda.

**Bitti sayılır:** check temiz; üç dilde örnek zincir çalışıyor; push.

**Kapsam dışı:** Diğer diller, paket yöneticisi yayını.
