# 06c — Kısıtlı kaynakta davranış (kartsız)

**Amaç:** Küçük kartı taklit eden koşullarda (1 CPU, 128–256 MB, yavaş disk) zincirin
davranışını görmek; bellek baskısında çalışma zamanının ayakta kaldığını kanıtlamak.

**Oku:** scripts/vm_run.sh; crates/edgeslotd/src/supervisor.rs (cgroup kısmı).

**Yapılacaklar**
- vm_run.sh ile `--mem 128` ve `--mem 256` armv7 koşuları; hangi testin neden düştüğü.
- Bellek sınırı aşan eklenti (cgroup memory.max) → yalnız o eklenti öldürülür/yeniden başlar; test.
- Modbus→MQTT zinciri VM'de, broker kopukken disk kuyruğu dolup boşalıyor mu.

**Bitti sayılır:** Sonuç JSON'ları repoda; OOM davranışı testli; sayılar "emülasyon, kart değil".

**Kapsam dışı:** Kart ölçümü; performans optimizasyonu.
