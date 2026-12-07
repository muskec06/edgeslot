# 04 — İmaj çekme sınırı (Docker Hub 429)

**Amaç:** Survey'de node-red ve zigbee2mqtt Docker Hub anonim sınırına takılıyor; mirror.gcr.io yalnız library imajlarını önbellekliyor.

**Oku:** import.rs kayıt erişimi (registry_ref, token); scripts/compose_survey.py `--mirror`.

**Yapılacaklar**
- 429'da `Retry-After`/üstel bekleme ile sınırlı yeniden deneme; içe aktarılan katmanların yerel önbelleği (aynı blob iki kez çekilmez).
- Kimlik bilgili çekme (`~/.docker/config.json` auth) zaten varsa belgelenir; yoksa eklenir. Hesap/ücret kararı kullanıcıda.

**Bitti sayılır:** Aynı imajın ikinci aktarımı ağdan blob çekmiyor (test); 429 açık iletiyle bekleyip yeniden deniyor (sahte kayıt testi).

**Kapsam dışı:** Ücretli registry hesabı açmak.
