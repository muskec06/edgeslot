# Faz 0 — eski devir notları

### faz-0/01-iskelet — tamam (9018444)
- Ne var: Cargo workspace (crates/edgeslotd, edgeslot-proto `PROTOCOL_VERSION`, edgeslot-sdk, edgeslot-bench, examples/hello-plugin); scripts/setup.sh, scripts/check.sh; .github/workflows/check.yml; .cargo/config.toml (rust-lld); LICENSE.
- Sonraki adımın kullanacağı: `edgeslot-proto` (manifest tipleri buraya ya da edgeslotd'ye), workspace lint `unsafe_code = "deny"` (fd/mmap sınırında modül bazında `allow` + gerekçe).
- Çalıştır: `bash scripts/setup.sh && bash scripts/check.sh`
- Ölçüm: aarch64 edgeslotd statik ikili 338 888 bayt (bulut x86 üzerinde derlenmiş; kartta çalışma ölçülmedi). qemu-aarch64/qemu-arm `--version` duman testi geçti.
- Karar: D-008 (rust-lld ile çapraz bağlama), D-009 (qemu duman testi check'te).
- Açık/sorun: yok (GitHub Actions check yeşil).


