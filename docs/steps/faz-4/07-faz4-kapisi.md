# 07 — Faz 4 kapısı

**Amaç:** Filo yönetimi uçtan uca, sanal filoda (ve kart varsa kartta) çalışıyor mu?

**Oku:** docs/PROJECT.md §8; results/ son kapı dosyaları.

**Yapılacaklar**
- `gate_faz4.py`: en az 20 sanal cihaz (x86 süreçleri + armv7/aarch64 VM'ler) → kayıt → aşamalı güncelleme
  (iyi sürüm yayılır, kötü sürüm canary'de durur) → çalışma zamanı güncellemesi → anahtar iptali → kopan
  cihazın yeniden bağlanınca yakalaması; cihaz başı ek bellek ve ağ trafiği ölçülür.
- Faz raporu; devam / yön değiştir / dur sorulur.

**Bitti sayılır:** Kapı yeşil, rapor repoda.

**Kapsam dışı:** Yayın (D-062: kullanıcı kararı olmadan yok).
