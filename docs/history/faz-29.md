# Faz 29 — devir notları (arşiv)

### faz-29/01-yedek-akisi — tamam (409c040)
- Ne var: fleet store.rs `backup_spool` (`Spooled`), backup.rs `create` (ara dosya, `history: Option<(&mut dyn Read, u64)>`), history.rs `history_file`/`encode_snapshot`, http.rs `Response::file`/`body_bytes` (`park` kutulandı); edgeslotd package.rs `write_archive_with`, `Streamed`; history_load.py `--runs quiet,backup`, `--server`
- Sonraki adımın kullanacağı: edgeslotd lockfile.rs, tool `agent` kolu
- Çalıştır: `python3 scripts/history_load.py --runs quiet,backup`
- Ölçüm (x86, 10k + 10k, 30 s'de bir 310 MB yedek): RSS tepesi 562 / 551 MB (+12 MB; önce 1,32 GB, +772 MB); p99 3,1 / 2,3 ms; en uzun yanıt 141 ms (önce 123)
- Karar: D-193
- Açık: kayıtlar kilit altında ara dosyaya yazılıyor (~100 MB, en uzun yanıt 141 ms); `admin backup --data` geçmişi belleğe okuyor

### faz-29/02-kilit-kok-nedeni — tamam (22af077)
- Ne var: edgeslotd lockfile.rs `try_lock` → `Held` (POSIX kayıt kilidi `fcntl_lock`, aynı süreç için yol tablosu `HELD`); fleet observe.rs `Lock` `Held` tutar; tool testinden yeniden deneme kalktı
- Neden: flock açık dosyaya bağlı; başka iş parçacığının fork'ladığı çocuk exec'e kadar kilidi paylaşıyordu
- Sonraki adımın kullanacağı: users.rs `Caller`, `required`; devices.rs, rollouts.rs, configs.rs, actions.rs seçicileri
- Çalıştır: `cargo test -p edgeslotd --lib lockfile`
- Ölçüm (x86): önce bırakılan kilit 6000 denemede 806–2428 kez meşgul; şimdi 0; tests/fleet.rs 200/200 yeniden denemesiz (`results/2026-12-12-agent-lock-200.json`)
- Karar: D-194 (D-176'nın kilit türü)
- Açık: kilit dosyası süreç içinde başka yerde açılıp kapanırsa kilit düşer (belgelendi; açan yok)
