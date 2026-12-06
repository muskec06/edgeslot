# 05 — Faz 10 ölçümleri yerel aarch64'te

**Amaç:** compose, subuid ve veri bağlama x86 konteynerde ölçüldü; arm-native iş akışında (bulut VM,
kart değil) da koşsun.

**Oku:** .github/workflows/arm-native.yml; scripts/compose_check.py, subuid_check.py, influx_check.py.

**Yapılacaklar**
- İş akışına compose_check, subuid_check, influx_check (continue-on-error, artefakt).
- AppArmor kısıtında (D-104 ölçümü) subuid yolunun ne yaptığını ölç ve yaz.

**Bitti sayılır:** Sonuçlar results/*-aarch64-native.json; etiketli (bulut VM, kart değil).

**Kapsam dışı:** Gerçek kart (D-049).

**Not (uygulama):** edge-stack'in influxdb'si 1.11-alpine oldu (1.8-alpine'ın arm64 imajı yok, 1.8 Debian glibc<2.33). İki iş akışı koşusu: 47694098844 (subuid, influx), 47695651656 (compose). Root olarak compose ve influx geçti; subuid AppArmor kısıtında eski davranışa düşüyor (ölçüldü, beklenen).
