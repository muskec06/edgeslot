# 00a — Filo sunucusunu ayrı depoya taşıma: hazırlık

**Amaç:** Kullanıcı kararı: filo sunucusu (tescilli, D-221) ayrı, gizli bir depoya taşınacak. Bu adım taşımayı tekrarlanabilir ve sınanmış hâle getirir; açık depoda hiçbir şeyi silmez.

**Oku:** crates/edgeslot-fleet/Cargo.toml, crates/edgeslot-tool/Cargo.toml, scripts/check.sh, scripts/release.sh.

**Yapılacaklar**
- scripts/split_fleet.py: gizli deponun ağacını geçmişiyle kurar (git subtree split, dosyalar yine crates/edgeslot-fleet altında); edgeslotd ve edgeslot-tool açık depoya sabit commit'li git bağımlılığı; gömülü install.sh aynı commit'ten kopya (scripts/sync_runtime.sh ikisini birlikte taşır); ajan–sunucu testi crates/edgeslot-fleet/tests/agent.rs; filo betikleri, FLEET.md, filo sonuçları; Faz 18–34 kapıları arşiv.
- Kurulan ağaçta yeni check.sh temiz.
- Ad değerlendirmesi ve "ne değişir" listesi (00b).

**Kapsam dışı:** Depoyu oluşturmak, açık depodan silmek (00b, kullanıcı onayıyla).

**Bitti sayılır:** split_fleet.py çıktısında check temiz; 00b dosyası yazılı.
