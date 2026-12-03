# 07 — Faz 0 kapısı

**Amaç:** Faz 0 hedefini uçtan uca kanıtlamak ve Faz 1'i netleştirmek.

**Oku:** docs/PROJECT.md §8 (yalnız tablo); results/ son dosya.

**Yapılacaklar**
- `examples/chain/`: sahte sensör (pty'den okur) → süzgeç → kaydedici; üçü de ayrı eklenti.
- `scripts/gate_faz0.py`: zinciri koşturur; veri doğruluğu, eklenti öldürme, izinsiz aygıt reddi, boşta bellek ≤5 MB.
- Faz raporu (docs/reports/, ≤40 satır).
- Kullanıcıya sor: eldeki kart(lar), ilk gerçek protokol (öneri: Modbus; kendi saha toplayıcımız ilk kullanıcı).
- Faz 1 adım dosyalarını yanıta göre güncelle, STATUS tablosunu kur; `scripts/board_run.sh` ve kurulum notunu hazırla.

**Bitti sayılır:** Kapı betiği yeşil, rapor yazıldı, kullanıcı kararı DECISIONS'ta.

**Kapsam dışı:** Faz 1 işleri.
