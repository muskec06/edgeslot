# Faz 23 devir notları

### faz-23/01-calisma-zamani-ota — tamam (dbd2987)
- Ne var: edgeslotd selfupdate.rs `Runtime::start_named(root, name, require_ok, log)`, `healthy()`, `running()`, sunucuya ulaşamayan denemede geri dönüş; edgeslot `--version`, ajan döngüsünde `exec_self`, `AGENT_SLOT`, nabızda `agent`; release.sh `edgeslot-<v>.slot`; install.sh ajanı slot olarak kurar (`/usr/local/bin/edgeslot` → göreli bağ)
- edgeslotd OTA'sı D-056'dan beri vardı; adım ajan ikilisine daraltıldı (adım dosyasında not)
- Sonraki adımın kullanacağı: nabız `agent` alanı (sunucu henüz saklamıyor), `failed` listesinde `edgeslot <v>`; yayın/pin paket adı `edgeslotd`/`edgeslot`
- Çalıştır: `cargo test -p edgeslot-tool --test fleet an_agent_updates_itself`
- Ölçüm: yok (x86 testi 23 s, çoğu 13 s deneme süresi)
- Karar: D-165
- Açık: test kancası `EDGESLOT_TEST_BROKEN_AGENT`; `--version` sınamasını geçip deneme sayacına ulaşmadan çöken ikili geri dönmez (edgeslotd için de aynı)

### faz-23/02-calisma-zamani-yayini — tamam (6feba67)
- Ne var: fleet devices.rs `RUNTIME_PACKAGES`, `installed(status, pkg)` (çalışma zamanı/ajan: `trial` → `running`), `clean_runtime`, satırda `agent`, `?runtime=`/`?agent=`, özette `agents`; rollouts.rs hedefleri yalnız slotu olan cihazlar, denemedeki hedef beklemez; releases.rs kullanım sayımı; ajan nabzında `runtime` (update.json alanları); panel: "Agent versions" kartı, cihaz kutucuğunda ajan sürümü + tutulmayan güncelleme; demo ajan sürümleri
- Sonraki adımın kullanacağı: yok (03 users.rs'e döner)
- Çalıştır: `cargo test -p edgeslot-tool --test fleet agent_rollout`
- Ölçüm: yok (iki gerçek ajanlı test x86'da 28,6 s)
- Karar: D-166
- Açık: kartta denenmedi; denemesi bitmeyen cihaz yayın zaman aşımına düşmez (ajan denemesi en çok 3 tur + 10 s)

