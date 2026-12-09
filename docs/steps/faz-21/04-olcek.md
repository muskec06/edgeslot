# 04 — Ölçek

**Amaç:** Tek sunucunun kaç cihazı taşıdığını ölçmek ve darboğazı gidermek.

**Oku:** crates/edgeslot-fleet/src/store.rs (update, dosya yazımı), devices.rs (heartbeat), scripts/fleet_sim (varsa).

**Yapılacaklar**
- Yük aracı: N sanal cihaz (imzalı nabız, gerçek HTTP), 1000 / 5000 / 10000 cihazda: nabız p50/p99 gecikmesi, sunucu RSS, CPU, disk yazımı/s.
- Profil ve düzeltme: nabız başına dosya yazımı (canlı durumun bellekte tutulup aralıklı yazılması), kilit çekişmesi, panel listesinin sayfalanması.
- results/<tarih>-fleet-scale.json (x86; makine bilgisiyle).

**Kapsam dışı:** çok sunuculu/kümeli kurulum, harici veritabanı.

**Bitti sayılır:** 5000 cihaz, 30 s nabız aralığıyla p99 < 100 ms (x86) veya darboğaz belgelenmiş.
