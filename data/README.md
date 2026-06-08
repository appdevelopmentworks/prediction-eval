# data/ — 利用者の入力データ置き場

自分の予想 CSV など、**個人データを置くためのフォルダ**です。

- このフォルダの中身は **`.gitignore` で除外**され、リポジトリには push されません
  (`.gitkeep` と この `README.md` だけが追跡対象)。
- アプリの「CSV をドラッグ&ドロップ」にここの CSV を投入して使います。
- 形式は `code,name,predicted_date,direction[,market]`(UTF-8 / SJIS / 日本語ヘッダ可)。

サンプル(コミット対象)は `docs/sample-predictions.csv` にあります。
