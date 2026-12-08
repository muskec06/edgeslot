# Faz 16 — eski devir notları

### faz-16/01-kapsam — tamam (24e463f)
- Ne var: D-131 (kapı: devam, kapsam taslaktaki gibi); 03 güncellendi: `user` yalnız container yolunda (`--user`), yerel yolda not; Faz 15 tablosu ve notları docs/history/faz-15.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-16/02-gecici-klasor.md; testlerdeki `tmp(`/`scratch(` yardımcıları
- Karar: filo paneli, yayın, kart yine ertelendi (kullanıcı kararı)

### faz-16/02-gecici-klasor — tamam (019781b)
- Ne var: scripts/check.sh koşu başına `TMPDIR=/tmp/es.XXXX`, sonda "info tmp: N entries left…, M new /tmp/edgeslot-* outside" ve silme (başarısızlıkta/`EDGESLOT_KEEP_TMP=1` ile kalır)
- Sonraki adımın kullanacağı: check.sh son satırlarındaki tmp sayısı
- Çalıştır: `bash scripts/check.sh`
- Ölçüm (x86 kapsayıcı): bir check koşusu TMPDIR'de 202 girdi bıraktı, hepsi silindi; dışarıda yeni /tmp/edgeslot-* yok
- Karar: D-132 (Drop'lu yardımcılar yerine TMPDIR kapsamı)
- Açık/sorun: check dışında elle `cargo test` hâlâ /tmp'de klasör bırakır (pid'li adlar)

