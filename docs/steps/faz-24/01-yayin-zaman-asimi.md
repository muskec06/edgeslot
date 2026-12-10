# 01 — Yayında takılan cihaz ve hesap kilitleme adaleti

**Amaç:** Denemesi hiç bitmeyen (ya da hiç dönmeyen) cihaz bir yayını sonsuza dek bekletmesin; kullanıcı adını bilen biri o hesabı başarısız denemelerle kilitleyemesin (faz-23 açıkları).

**Oku:** crates/edgeslot-fleet/src/rollouts.rs (`step`, "trial" durumu), users.rs (`Limiter`, `user_login`), docs/FLEET.md (Rollouts).

**Yapılacaklar**
- Yayına hedef başına süre sınırı (`deadline`, varsayılan soak × 3 + 10 dk): süresi geçen hedef "timed_out" sayılır, başarısızlık eşiğine girer; panelde ayrı gösterilir.
- Kullanıcı adı sınırı adres başına ayrılır (ad + istemci adresi anahtarı) ve doğru parola + kod her zaman bir kez geçebilir; toplu deneme yine IP sınırına takılır.
- Belge ve SECURITY.md güncellemesi.

**Kapsam dışı:** Yayın ilkesinin başka değişiklikleri.

**Bitti sayılır:** Takılan cihazlı yayın testi; başka adresten kilitleme denemesi testi.
