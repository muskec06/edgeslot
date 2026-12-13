# Faz 30 — eski devir notları

### faz-30/01-kapsamli-gecmis — tamam (30438e6)
- Ne var: store.rs `Sample.groups`/`GroupCount`; devices.rs `group_counts`, `shared`, `GROUPS`, `history_in` (`?group=`); `App.history_by`, `serve --history-by`; history.rs biçim 2; scope.rs `/history` kolu; panel `ownHistory()`; examples/history_groups.rs
- Sonraki adımın kullanacağı: scope.rs `POST devices/bulk` kolu (`new_work`), devices.rs `labels`, `valid_label`
- Çalıştır: `cargo run -p edgeslot-fleet --release --example history_groups`
- Ölçüm (x86, 10k cihaz, 64 site, 2880 örnek): örnek başına 0,28 ms; bellek +6 MB; history.bin +3,9 MB (`results/2026-12-12-history-groups.json`)
- Karar: D-199
- Açık: biçim 2'yi eski sunucu okuyamaz (geri dönüşte geçmiş kenara bırakılır)
