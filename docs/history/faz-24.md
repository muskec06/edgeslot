# Faz 24 devir notları

### faz-24/01-yayin-zaman-asimi — tamam (dc073e8)
- Ne var: fleet rollouts.rs `TargetState::TimedOut`, `Rollout.deadline` + `Rollout::deadline()` (varsayılan timeout + 3×soak + 600), devam ettirmede duraklama süresi `since`'e eklenir; users.rs `Limiter::with_tries`, `NAME_TRIES`; api.rs `user_limiter` (ad+adres), `name_limiter` (100/dk), `code_limiter`; panel "Timed out" durumu, sağlık kutucuğunda deadline
- Sonraki adımın kullanacağı: yok (02 panel JS)
- Çalıştır: `cargo test -p edgeslot-fleet --lib stuck_on_trial one_address_cannot`
- Ölçüm: yok
- Karar: D-171; SECURITY.md F6 güncellendi
- Açık: soak süresi cihaz çevrimdışı olsa da dolar (son nabız eski kalsa da sağlıklı sayılabilir); çok adresli saldırı adı dakikalık kilitleyebilir

