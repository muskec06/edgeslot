# Faz 28 — devir notları (arşiv)

### faz-28/01-anlik-goruntu-akisi — tamam (cc2d87a)
- Ne var: fleet history.rs `write_snapshot` (geçici dosyaya akışla, sağlama yolda, uzunluk sonda başlığa); metrics.rs `encode_to(.., spill_at, out)` + `SPILL` (1 MiB); sayılar baştaki listeden, giden cihaz boş yazılır; history_load.py `rss_write_extra_kb`
- Sonraki adımın kullanacağı: approval.rs (`may`), actions.rs
- Çalıştır: `python3 scripts/history_load.py --devices 10000 --history 10000 --seconds 180`
- Ölçüm (x86, 10k, aynı koşu): yazarken RSS tepesi 569 MB = bitiş (önce 1,13 GB); yazımsız koşudan +19 MB; 294 MB anlık görüntü 3,0 s (önce 2,4 s); p99 1,62 / sessiz 1,48 ms
- Karar: D-188
- Açık: yedek (`history_bytes`) hâlâ bellekte kuruyor; kararsız `a_second_agent_on_the_same_cache_refuses_to_start` (fork–exec arası paylaşılan flock) yeniden denemeyle düzeltildi

