# 02 — Agent kilidi: kök neden

**Amaç:** `a_second_agent_on_the_same_cache_refuses_to_start` faz-28/01'de yeniden denemeyle yeşile döndü; neden doğrulanmadı (tahmin: fork ile exec arasında kilit tanımlayıcısının paylaşılması). Yeniden deneme bir hatayı gizliyor olabilir: sahada iki agent aynı önbelleğe yazabilir.

**Oku:** crates/edgeslotd/src/lockfile.rs, crates/edgeslot-tool/src/main.rs (`agent` kolu), crates/edgeslot-tool/tests/fleet.rs (testin kendisi).

**Yapılacaklar**
- Testi yeniden denemesiz 200 kez koştur, başarısızlık oranını ve anını kaydet.
- Nedeni bul (flock/OFD kilidi, CLOEXEC zamanlaması, testin süreç bekleme sırası); düzeltmeyi kilit katmanında yap.
- Yeniden deneme testten kalkar; 200 koşu yeniden denemesiz yeşil.

**Kapsam dışı:** Agent'ın başka kilit tasarımı (pid dosyası vb.), çalışma zamanı kilitleri.

**Bitti sayılır:** Neden devir notunda tek cümleyle; 200/200 yeşil (x86).
