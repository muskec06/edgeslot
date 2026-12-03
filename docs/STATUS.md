# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-0/05-yetki-fd
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-03-faz-0-ara.md
**Tamamlanan fazlar:** yok

## Fazlar

| Faz | Ad | Adım | Durum |
| --- | --- | --- | --- |
| 0 | Çekirdek kanıtı | 7 | aktif |
| 1 | Gerçek kart, gerçek protokol | 7 | bekliyor |
| 2 | Paket ve güncelleme | — | adımlar Faz 1 kapısında yazılır |
| 3 | Yayın | — | bekliyor |
| 4 | Filo yönetimi | — | bekliyor |

## Faz 0

**Faz 0 tümüyle x86 Linux'ta ve sahte aygıtlarla yürür; gerçek kart Faz 1'de gerekir (CLAUDE.md "Donanım kuralı").**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-iskelet](steps/faz-0/01-iskelet.md) | tamam | 9018444 |
| [02-manifest](steps/faz-0/02-manifest.md) | tamam | 5155c5c |
| [03-surec-yoneticisi](steps/faz-0/03-surec-yoneticisi.md) | tamam | 04e7971 |
| [04-veri-yolu](steps/faz-0/04-veri-yolu.md) | tamam | 734ac14 |
| [05-yetki-fd](steps/faz-0/05-yetki-fd.md) | bekliyor | |
| [06-ayak-izi](steps/faz-0/06-ayak-izi.md) | bekliyor | |
| [07-faz0-kapisi](steps/faz-0/07-faz0-kapisi.md) | bekliyor | |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Faz 1 başlamadan: hangi kart(lar) elde var (Raspberry Pi modeli / BeagleBone)?

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-0/02-manifest — tamam (5155c5c)
- Ne var: crates/edgeslotd/src/manifest.rs (`Manifest`, `parse`, `validate`, `validate_set`, `check_dir`, `summary`), src/lib.rs, `edgeslotd check <klasör>`; examples/slots/{counter,doubler,printer}; tests/check_cli.rs + fixtures.
- Sonraki adımın kullanacağı: `manifest::check_dir(&Path) -> Report { loaded: Vec<Loaded>, errors, warnings }`, `Loaded::exec_path()`, `Manifest.args`, `Manifest.limits`.
- Çalıştır: `cargo run -p edgeslotd -- check examples/slots`
- Ölçüm: aarch64 edgeslotd 570 760 bayt (serde+toml ile; x86'da çapraz derleme).
- Karar: D-010 (serde+toml), D-011 (konu başına tek yayıncı), D-012 (manifest yeri ve exec çözümü).
- Açık/sorun: Eksik `exec` yalnızca uyarı (örnek eklentiler 03/04'te yazılacak).


### faz-0/03-surec-yoneticisi — tamam (04e7971)
- Ne var: edgeslotd/src/supervisor.rs (`Supervisor::{new,start_all,tick,status,shutdown}`, `ChildSetup` pre_exec), limits.rs (cgroup v2 / RLIMIT_DATA), logfile.rs (`RotatingLog`), `edgeslotd run <klasör> [--state-dir]`, src/bin/edgeslot-testee.rs (test eklentisi), tests/supervisor.rs.
- Sonraki adımın kullanacağı: `spawn_plugin`/`ChildSetup` — 04/05 burada eklentiye soket ve fd geçirecek (pre_exec'te dup2); `Supervisor::tick` ana döngü (50 ms).
- Çalıştır: `cargo test -p edgeslotd --test supervisor`
- Ölçüm: aarch64 edgeslotd 665 400 bayt (x86'da çapraz derleme).
- Karar: D-013…D-016.
- Açık/sorun: cgroup v2 yolu bu bulutta (v1 hibrit) test edilemedi; testler RLIMIT_DATA yolunu sınar → Faz 1'de kartta doğrulanacak (Pi OS'ta bellek denetleyicisi varsayılan kapalı olabilir). Daemon SIGKILL ile ölürse eklentinin alt süreçleri (torunlar) kalabilir; yalnız cgroup.kill ile çözülür.

### faz-0/04-veri-yolu — tamam (734ac14)
- Ne var: edgeslot-proto (msg.rs `Msg` kodlama, wire.rs `send/recv` + SCM_RIGHTS, layout.rs halka düzeni); edgeslot-sdk (`Client::from_env`, `Publisher::send/send_with`, `Subscriber::recv/try_recv/recv_timeout/lost`, map.rs tek unsafe modül); edgeslotd bus.rs (`Bus`, `Topic::create`), control.rs (`serve`, `Grants`); edgeslot-bench.
- Sonraki adımın kullanacağı: `control::serve` (05'te aygıt isteği mesajı buraya), `wire::send(.., fds)`, `ChildSetup` (pre_exec).
- Çalıştır: `cargo run -p edgeslot-bench --release -- --quick`
- Ölçüm: x86 bulut (4 vCPU Xeon 2.1 GHz), 1 KB: p50 41.6 µs, p99 178 µs, max 3.2 ms (20 000 mesaj, 200 µs aralık, kayıp 0); akış 1 528 MB/s, %9.9 kayıp (yazar okurdan hızlı). Kartta ölçülmedi.
- Karar: D-017…D-020 (futex, salt-okunur halka, SEQPACKET + fd env, kopya modeli).
- Açık/sorun: Rapor: docs/reports/2026-12-03-faz-0-ara.md.
