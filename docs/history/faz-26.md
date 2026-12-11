# Faz 26 devir notları

### faz-26/01-gecmis-yazim-gecikmesi — tamam (af92349)
- Ne var: fleet history.rs `writer_priority(idle)` (SCHED_IDLE; kapanıştaki kayıt öncesi normale), `trial()` (yalnız ölçüm: `EDGESLOT_FLEET_HISTORY_TRIAL`=normal|nosync|dry); main.rs yazıcı iş parçacığı adı "history"; history_load.py `--trials`, `--runs`
- Sonraki adımın kullanacağı: yok
- Çalıştır: `python3 scripts/history_load.py --seconds 180 --trials normal`
- Ölçüm (x86, 10k cihaz, 10 s'de bir yazım, yük üreticiyle aynı 4 CPU): p99 sessiz 1,0 / normal öncelik 24,6 / SCHED_IDLE 10,9 ms; fsync'siz ve yazımsız denemelerde 17–39 ms (kaynak IO değil, CPU payı); en kötü istek 403 ms (anlık görüntü)
- Karar: D-180
- Açık: hedef "≤2× sessiz" tutmadı (kalan ≈ kilit tutma ≤9 ms; CHUNK küçültme denenmedi); ayrıcalıksız sunucu kapanışta normale dönemeyebilir; musl wrapper ENOSYS → doğrudan syscall; tool testleri /tmp/es-agent-* klasörlerini silmiyor (disk 21 GB doldu)

### faz-26/02-kurulumda-sunucu-anahtari — tamam (2cf3d7e)
- Ne var: fleet devices.rs `POST /enroll-tokens` yanıtına `server_key`; panel kayıt sayfası kurulum satırına (install.sh ve agent) `--server-key <hex>`; tools tests/fleet.rs `Env.server_key`, `round_with`
- Sonraki adımın kullanacağı: yok
- Çalıştır: `cargo test -p edgeslot-tool --test fleet the_install_line`
- Ölçüm: yok; panel Playwright ile denendi (satırdaki anahtar = server.pub, sayfa hatası 0, x86)
- Karar: yok (D-176'nın uygulaması)
- Açık: elle kurulan cihazda pin yoksa ilk temas belirler; pin kayıt jetonunu korumaz (https gerekir); anahtar döndürme yok

### faz-26/03-iki-kisi-onayi — tamam (bdb10a0)
- Ne var: fleet rollouts.rs `State::Proposed`, `Rollout.approved_by/approved`, `decide()` (`POST /rollouts/<id>/approve|reject`, not alanı); api.rs `require_approval` (`serve --require-approval`, `/info`); observe.rs `rollouts{state="proposed"}`; panel: "Propose rollout", Approve/Reject/Withdraw, "Awaiting approval"
- Sonraki adımın kullanacağı: olaylar `rollout.approve`, `rollout.reject` (04 zincirine girer)
- Çalıştır: `cargo test -p edgeslot-fleet --lib a_proposed_rollout`
- Ölçüm: yok; panel Playwright ile iki kullanıcıyla denendi (olga önerir, ada onaylar; sayfa hatası 0, x86)
- Karar: D-181
- Açık: yapılandırma ve eylemler için onay yok (kapsam dışı); onay bekleme süresi sınırı yok

### faz-26/04-zincirli-denetim-kaydi — tamam (ef564a1)
- Ne var: fleet store.rs `Event.prev`, `Data.last_event` (açılışta son satırdan), `event_log()`; api.rs `GET /events/export` (admin, imzalı son satır); edgeslotd sign.rs `events_text`, `sign_events`, `verify_events`; edgeslot-tool audit.rs `verify`, `line_hash`; `edgeslot verify-events`; panel "Signed log"
- Sonraki adımın kullanacağı: `edgeslot_tool::audit::verify(text, key)` (kapı)
- Çalıştır: `cargo test -p edgeslot-fleet --lib the_event_export` · `cargo test -p edgeslot-tool --lib audit`
- Ölçüm: yok; uçtan uca: demo sunucu → dışa aktar → doğru anahtar ✓, yanlış anahtar ✗, değişen satır ✗ (x86)
- Karar: D-182
- Açık: veri + anahtar ele geçirilirse tam yeniden yazım ancak dışarıda saklanan önceki dışa aktarımla yakalanır; dışa aktarım store kilidi altında okunur (≤40 MiB)

### faz-26/05-faz26-kapisi — tamam (bu commit)
- Ne var: scripts/gate_faz26.py (yük: idle < normal aynı koşuda; musl'de history iş parçacığı SCHED_IDLE; anahtarlı kurulum; gerçek HTTP'de onay; imzalı dışa aktarım + `edgeslot verify-events` dört bozma; faz 24/25 kontrolleri; birim; boyut); results/2026-12-11-gate-faz26.json; Faz 27 adım dosyaları
- Sonraki adımın kullanacağı: scripts/history_load.py `--trials`, examples/history_size.rs (faz-27/01)
- Çalıştır: `python3 scripts/gate_faz26.py --quick`
- Ölçüm (x86): 12/12; nabız p99 sessiz 1,5 / normal 15,9 / idle 10,6 ms; kilit ≤8 ms
- Karar: D-183
- Açık: normal–idle farkı koşudan koşuya değişiyor (24,6→15,9 ms normal)

## Faz 26

**Kurumsal güven: geçmiş yazımında gecikme kaynağı, kurulum satırında sunucu anahtarı (TOFU kapanışı), yayın için iki kişi onayı, zincirli denetim kaydı (kapı kararı: devam, D-179). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-gecmis-yazim-gecikmesi](../steps/faz-26/01-gecmis-yazim-gecikmesi.md) | tamam | (af92349) |
| [02-kurulumda-sunucu-anahtari](../steps/faz-26/02-kurulumda-sunucu-anahtari.md) | tamam | (2cf3d7e) |
| [03-iki-kisi-onayi](../steps/faz-26/03-iki-kisi-onayi.md) | tamam | (bdb10a0) |
| [04-zincirli-denetim-kaydi](../steps/faz-26/04-zincirli-denetim-kaydi.md) | tamam | (ef564a1) |
| [05-faz26-kapisi](../steps/faz-26/05-faz26-kapisi.md) | tamam | (bu commit) |

