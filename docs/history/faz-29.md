# Faz 29 — devir notları (arşiv)

### faz-29/01-yedek-akisi — tamam (409c040)
- Ne var: fleet store.rs `backup_spool` (`Spooled`), backup.rs `create` (ara dosya, `history: Option<(&mut dyn Read, u64)>`), history.rs `history_file`/`encode_snapshot`, http.rs `Response::file`/`body_bytes` (`park` kutulandı); edgeslotd package.rs `write_archive_with`, `Streamed`; history_load.py `--runs quiet,backup`, `--server`
- Sonraki adımın kullanacağı: edgeslotd lockfile.rs, tool `agent` kolu
- Çalıştır: `python3 scripts/history_load.py --runs quiet,backup`
- Ölçüm (x86, 10k + 10k, 30 s'de bir 310 MB yedek): RSS tepesi 562 / 551 MB (+12 MB; önce 1,32 GB, +772 MB); p99 3,1 / 2,3 ms; en uzun yanıt 141 ms (önce 123)
- Karar: D-193
- Açık: kayıtlar kilit altında ara dosyaya yazılıyor (~100 MB, en uzun yanıt 141 ms); `admin backup --data` geçmişi belleğe okuyor
