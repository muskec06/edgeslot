# Faz 28 — devir notları (arşiv)

### faz-28/01-anlik-goruntu-akisi — tamam (cc2d87a)
- Ne var: fleet history.rs `write_snapshot` (geçici dosyaya akışla, sağlama yolda, uzunluk sonda başlığa); metrics.rs `encode_to(.., spill_at, out)` + `SPILL` (1 MiB); sayılar baştaki listeden, giden cihaz boş yazılır; history_load.py `rss_write_extra_kb`
- Sonraki adımın kullanacağı: approval.rs (`may`), actions.rs
- Çalıştır: `python3 scripts/history_load.py --devices 10000 --history 10000 --seconds 180`
- Ölçüm (x86, 10k, aynı koşu): yazarken RSS tepesi 569 MB = bitiş (önce 1,13 GB); yazımsız koşudan +19 MB; 294 MB anlık görüntü 3,0 s (önce 2,4 s); p99 1,62 / sessiz 1,48 ms
- Karar: D-188
- Açık: yedek (`history_bytes`) hâlâ bellekte kuruyor; kararsız `a_second_agent_on_the_same_cache_refuses_to_start` (fork–exec arası paylaşılan flock) yeniden denemeyle düzeltildi

### faz-28/02-toplu-eylem — tamam (988c836)
- Ne var: fleet actions.rs `Bulk` (kayıt türü `bulk-actions`), `bulk_api` (`GET/POST /actions`, `/actions/<id>`, `approve|reject`), `dispatch`; `Action.bulk`; `prune` açık eylemi silmez; panel: Cihazlar → "Bulk action", Actions sayfası
- Sonraki adımın kullanacağı: önerili üç tür (rollout `proposed`, config `pending`, bulk `proposed`), approval.rs
- Çalıştır: `cargo test -p edgeslot-fleet --lib a_bulk_action_waits`
- Ölçüm: yok (panel elle: öneri → başka admin onayı, Playwright, x86)
- Karar: D-189
- Açık: seçim kutuları yerine seçici (arama kutusunun etiket kısmı); demo cihazlar eylemi yürütmez (queued kalır)

### faz-28/03-onay-bildirimi — tamam (fdd84b0)
- Ne var: fleet approval.rs `Pending`, `pending(&Data)` (yayın/yapılandırma/toplu); alerts.rs tür `approval.pending` (kararla hemen kapanır); `GET /api/v1/approvals`; özet `approvals_pending`; metrik `edgeslot_fleet_pending_approvals{kind}`; panel: üst çubuk rozeti + "Awaiting approval" sayfası
- Sonraki adımın kullanacağı: anchor.rs `Anchors`, observe.rs metrikleri, `info()`
- Çalıştır: `cargo test -p edgeslot-fleet --lib a_proposal_left_waiting`
- Ölçüm: yok (panel elle, Playwright, x86)
- Karar: D-190
- Açık: bildirim yalnız webhook (e-posta kapsam dışı)

### faz-28/04-denetim-gorunumu — tamam (4f0900d)
- Ne var: fleet anchor.rs `Anchors::view`, `anchor_delivered` (yerleşik uyarı `builtin-audit-anchor`, tür `audit.anchor_failed`); alerts.rs `deliver_due` sabitleme gönderimini bildiriyor, kural tikinde yerleşik uyarı kapanmıyor; `/info audit_anchor`; metrikler `audit_anchor_last_time_seconds`, `audit_anchor_failed`; panel Etkinlik "Audit trail" kutusu + "Audit" süzgeci
- Sonraki adımın kullanacağı: gate_faz27.py (`check_anchor`, `check_config_approval`), actions.rs `bulk_api`
- Çalıştır: `cargo test -p edgeslot-fleet --lib an_anchor_given_up`
- Ölçüm: yok (panel elle, kapalı port hedefiyle, x86)
- Karar: D-191
- Açık: yok

### faz-28/05-faz28-kapisi — tamam (ea679fb)
- Ne var: scripts/gate_faz28.py (`check_rss`, `check_bulk`, `check_approval_notify`, `check_audit_visibility`, `--only`); results/2026-12-12-gate-faz28.json 14/14; faz raporu; docs/steps/faz-29/01–05
- Sonraki adımın kullanacağı: history.rs `write_snapshot`, metrics.rs `encode_to`, backup.rs
- Çalıştır: `python3 scripts/gate_faz28.py --quick`
- Ölçüm (x86, 10k + 10k): RSS yazarken +14 MB; p99 2,02 / 2,30 ms; toplu eylem 4/4 cihazda 5 s; bildirim 2 s / 3 s; sabitleme uyarısı 45 s
- Karar: D-192 (devam)
- Açık: demo bazen bir cihazı düşürür, toplu eylemi kuyrukta kalır (kapı bunu kabul ediyor)

## Faz 28 tablosu

**Ölçek ve onay akışı: geçmiş anlık görüntüsünün akışla yazılması, onaylı toplu eylem, bekleyen onay bildirimi, denetim izinin panelde görünmesi (kapı kararı: devam, D-187). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-anlik-goruntu-akisi](steps/faz-28/01-anlik-goruntu-akisi.md) | tamam | (cc2d87a) |
| [02-toplu-eylem](steps/faz-28/02-toplu-eylem.md) | tamam | (988c836) |
| [03-onay-bildirimi](steps/faz-28/03-onay-bildirimi.md) | tamam | (fdd84b0) |
| [04-denetim-gorunumu](steps/faz-28/04-denetim-gorunumu.md) | tamam | (4f0900d) |
| [05-faz28-kapisi](steps/faz-28/05-faz28-kapisi.md) | tamam | (ea679fb) |
