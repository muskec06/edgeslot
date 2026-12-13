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

### faz-29/03a-kapsamli-rol-sunucu — tamam (1fcd1e4)
- Ne var: fleet scope.rs (`Scope`, `covers`, `App::scope_gate`, `scope_filter`); `Token.scope`, `User.scope`, `Caller.scope`; devices.rs `list_in`, `summary_in`; API `scope` (tokens, users POST/PATCH), CLI `--scope`; `/info` `scope`
- Sonraki adımın kullanacağı: `scope_gate` (kapalı yolları burada açmak), `covers`, web/app.js
- Çalıştır: `cargo test -p edgeslot-fleet --lib scope::`
- Ölçüm: yok (gerçek HTTP elle, demo 6: kapsamlı operatör 2/6 cihaz, başka saha 404, tüm filoya yayın 403; x86)
- Karar: D-195; adım 03a/03b diye bölündü
- Açık: olaylar, uyarılar, gruplar, geçmiş, bakım pencereleri ve panel kapsamlı kullanıcıya kapalı (403) → 03b

## Faz 29

**Kurumsal işletme: yedeğin akışla alınması, agent kilidi kararsızlığının kök nedeni, etiket kapsamlı roller (saha ekibi yalnız kendi cihazları), denetim raporu (kapı kararı: devam, D-192). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-yedek-akisi](steps/faz-29/01-yedek-akisi.md) | tamam | (409c040) |
| [02-kilit-kok-nedeni](steps/faz-29/02-kilit-kok-nedeni.md) | tamam | (22af077) |
| [03a-kapsamli-rol-sunucu](steps/faz-29/03a-kapsamli-rol-sunucu.md) | tamam | (1fcd1e4) |
| [03b-kapsamli-rol-panel](steps/faz-29/03b-kapsamli-rol-panel.md) | tamam | (dad24df) |
| [04-denetim-raporu](steps/faz-29/04-denetim-raporu.md) | tamam | (7a1c5a3) |
| [05-faz29-kapisi](steps/faz-29/05-faz29-kapisi.md) | tamam | (635ff4a) |

### faz-29/03b-kapsamli-rol-panel — tamam (dad24df)
- Ne var: fleet scope.rs `Keep`, `LISTS` (süzme), `scope_gate` olay/grup/uyarı/onay/pencere/toplu eylem kolları; groups.rs `groups_in`, `events_in`; web/app.js `scoped()`, `parseScope`, kapsam rozeti, kullanıcı/anahtar formunda Scope
- Sonraki adımın kullanacağı: store.rs olay zinciri (`events.jsonl`), groups.rs `events_in`
- Çalıştır: `cargo test -p edgeslot-fleet --lib scope::`
- Ölçüm: yok (Playwright, demo 6, x86: kapsamlı operatör tüm sayfalarda yalnız izmir; kayıt sayfası gizli)
- Karar: D-196
- Açık: kapsamlı hesap için filo geçmişi grafiği yok (cihaz geçmişi var)

### faz-29/04-denetim-raporu — tamam (7a1c5a3)
- Ne var: fleet report.rs (`pairs`, `summary`, `csv`, `App::audit_report`); `GET /api/v1/audit/report?from=&to=&format=csv` (admin); panel Activity → "Audit report"
- Sonraki adımın kullanacağı: rapor JSON `summary`, `head.export` (`verify-events --anchor` ile), scripts/history_load.py, tests/fleet.rs
- Çalıştır: `cargo test -p edgeslot-fleet --lib report::`
- Ölçüm: yok (gerçek HTTP, demo 6, x86: 2 öneri → 1 onay 2 s, 1 ret; baş sonraki dışa aktarımda bulundu; `results/2026-12-12-audit-report.json`)
- Karar: D-197
- Açık: yapılandırmada `config.rollback` önerisi de çift sayılır (doğru); rapor tüm kaydı okur (dışa aktarım gibi, en çok 40 MiB)

### faz-29/05-faz29-kapisi — tamam (635ff4a)
- Ne var: scripts/gate_faz29.py (`check_backup`, `check_lock`, `check_scoped`, `check_report` + önceki kapıların kontrolleri, `--only`); Faz 30 adım dosyaları
- Sonraki adımın kullanacağı: devices.rs `GET history` ve örnekleme, scope.rs `scope_gate`, web/app.js Overview `#hist`
- Çalıştır: `python3 scripts/gate_faz29.py --quick`
- Ölçüm (x86, 10k+10k): yedek sırasında RSS +16 MB (567 / 550 MB), p99 1,9 ms, en uzun 114 ms; kilit testi 40/40; birim 93 / 112 / 90; musl 2,64 MB, panel 217 KB (`results/2026-12-12-gate-faz29.json`)
- Karar: D-198 (kapı geçti, devam)
- Açık: kart ölçülmedi (D-049)
