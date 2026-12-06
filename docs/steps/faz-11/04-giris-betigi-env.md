# 04 — Atılan giriş betiğinden ortam varsayılanları

**Amaç:** import giriş betiğini atıyor ve not düşüyor; influxdb 2.7 `INFLUXD_BOLT_PATH` vb. için elle
`--env` gerekti (Faz 10/05). Betikteki basit varsayılanlar (`export X=${X:-değer}`, `: ${X:=değer}`) okunup
öneri olsun (`--try` ve not), istenirse uygulansın.

**Oku:** import.rs (giriş betiği tespiti), trial.rs (`--try` önerileri); D-105.

**Yapılacaklar**
- sh betiğinden yalnız sabit değerli varsayılanları çıkar (komut ikamesi yok); not + `suggest: --env`.
- import_try ve import_batch'te influxdb/postgres benzeri imajlarla ölç.

**Bitti sayılır:** influxdb 2.7 önerilen `--env`lerle elle müdahalesiz çalışıyor; sayılar results/'ta.

**Kapsam dışı:** Betiği çalıştırmak/öykünmek.

**Not (uygulama):** import_batch ölçülmedi (`--try` yok, öneri üretmez; not yalnız metin). 05'in yan etkisi bulundu ve düzeltildi: `--mounts` ile postgres veri klasörü kendi yolunda olunca `--init` önerisi çıkmıyordu (import_try 5/7 → 6/7).
