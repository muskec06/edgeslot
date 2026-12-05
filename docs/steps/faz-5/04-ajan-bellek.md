# 04 — Ajan belleği ve boyutu

**Amaç:** x86'da ajan RSS'i (~3,7 MB) edgeslotd'den (~2,9 MB) büyük; armv7 VM'de ikisi ~0,9 MB. Ajan
sürekli çalışan ikinci süreç olduğundan bütçeye girer.

**Oku:** crates/edgeslot-tool/src/agent.rs, fetch.rs; results/2026-12-04-x86-fleet-sim-20.json.

**Yapılacaklar**
- Bellek dağılımını ölç (serde_json, tamponlar, curl alt süreci); indirme akışını dosyaya doğrudan yaz.
- Hedef: ajan boşta ≤ edgeslotd (x86 ve armv7 VM); ikili boyutu tablosuna `edgeslot` eklenir.

**Bitti sayılır:** ölçüm öncesi/sonrası results/'ta; check'te boyut satırı.

**Kapsam dışı:** Protokol değişikliği.
