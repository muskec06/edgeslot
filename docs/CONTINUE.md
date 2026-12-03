# Yeni oturumda devam

Bu repo kendi kendini anlatır: kurallar CLAUDE.md'de, durum docs/STATUS.md'de,
kararlar docs/DECISIONS.md'de. Sohbet geçmişi taşınmaz; gerekmez.

1. claude.ai/code'da (veya Claude Code'da) bu depoyla yeni oturum açın (dal: main).
2. Aşağıdaki istemi yapıştırın. Her oturumda aynı istem kullanılır.

```
CLAUDE.md'deki çalışma düzenine uy. docs/STATUS.md'deki sıradaki adımı uygula; bu oturumda
yalnızca o adım. Bitince: bash scripts/check.sh temiz → commit → main'e push → STATUS'a devir notu.
Kararları kendin ver, DECISIONS.md'ye yaz. Şu durumlarda dur ve sor: [KART] işaretli adımda
gerçek kartta koşu gerektiğinde, faz kapısında, ürün/maliyet/lisans/dış hizmet kararında.
Kart ölçümü uydurma. Son mesaj en fazla 10 satır.
```

[KART] adımlarında oturum sizden kartta tek bir komut çalıştırmanızı ister:
`cd ~/edgeslot && git pull && bash scripts/board_run.sh <ad> && git add results && git commit -m "results: <ad>" && git push`
