# 05 — Faz 10 ölçümleri yerel aarch64'te

**Amaç:** compose, subuid ve veri bağlama x86 konteynerde ölçüldü; arm-native iş akışında (bulut VM,
kart değil) da koşsun.

**Oku:** .github/workflows/arm-native.yml; scripts/compose_check.py, subuid_check.py, influx_check.py.

**Yapılacaklar**
- İş akışına compose_check, subuid_check, influx_check (continue-on-error, artefakt).
- AppArmor kısıtında (D-104 ölçümü) subuid yolunun ne yaptığını ölç ve yaz.

**Bitti sayılır:** Sonuçlar results/*-aarch64-native.json; etiketli (bulut VM, kart değil).

**Kapsam dışı:** Gerçek kart (D-049).
