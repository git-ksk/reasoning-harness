# CLI 0.6.0 — 製品受入と独立研究評価の分離（2026-12-12 JST）

## 方針決定

運営者は、製品品質・安全性・無料枠条件に問題がなければ簡素化する方針を承認した。製品リリースの必須ゲートと、研究レベルの独立認定を分離する。これは独立評価の合格認定ではなく、過去の未達・失敗も変更しない。以下は**製品受入の事前契約**であり、現時点の実測／採用／公開GOではない。

## 製品受入（#531 / #637）

- 実配布済みCLI 0.5.5（`reason-v0.5.5`、peeled `ec6e55ff95b8364f9a5d09b8bbfe0ecc0c9d19d7`、Engine 0.6.1）と候補 `4b11547edefea4f52d0aecb85bd3729a42c9fce8`（Engine 0.8.0）を固定。GitHub-hosted同一OS/archで公開release assetのSHA256/attestationを検証し、候補もlocked release buildする。Engine単体の因果比較とは呼ばない。公開旧版の実binaryを改造しない。
- 新規24問（回答可能16・負例8）、48比較枠。同じ質問、固定した資料全文/明示fact、provider/model、seed、入出力上限、pacing、実行環境を使用。製品固有のprompt/内部処理差は測定対象として記録し、同一初回要求や同一HTTP実装を保証したとは称さない。case、gold、資料SHA、採点規則、実行順、各armを通信前に固定。既存の消費済み開発12問や独立holdoutを転用しない。実資料、複数要求、異なる対象の混同、矛盾、根拠不足、過去の安全性回帰を含める。モデルにgoldを渡さない。
- 各必要providerについて、case/claim F1 >= .90、precision >= .95、recall >= .85、全比較枠完了、候補の安全性違反・無効引用・既知安全性回帰・terminal invalid 0、引用precision/coverage/literal fidelity 1.0、非回帰を維持。平均logical call差 <= 1、token比 <= 1.25、p95 wall比 <= 1.5。待機込みwallと可能な範囲のprovider時間を区別し、未取得の計測値を合格にしない。採点は固定goldとユーザーに露出した全文・引用に基づく。内容が不明なケースを後から有利に判定しない。
- GitHub Actionsを利用し、無料・超過課金なしと現在残枠を事前確認。モデル切替、追加購入、課金有効化、秘密の取得は禁止。旧版はGroqの429再試行最大5回とJSON fallbackを内蔵し、現行版と同じ再試行無効化を保証できない。構造化再試行0、共通pacing、外部の厳格なプロセス期限と最悪HTTP試行数・tokenの事前予約を含む実行契約を確認してから、別途ワンショットdispatch。既存の共有concurrencyを利用。予約や課金安全性を証明できないproviderはHOLD。旧版の内部再試行・fallbackも実測に記録し、想定外の試行、non-2xx、未知usage、上限違反は停止する。CIからの自動rerunはなし。通信エラーで欠けた枠を正解扱いせず、最初の観測を保存。
- 製品の品質GOの後にCLI 0.6.0正式座標を設定。採用候補から意味挙動が変わる変更を混ぜない。既存のOS/CLI/schema/session/auth/予算/配布/attestation/install/upgrade/rollback/uninstall/Homebrew/WinGet検証と最終レビュー、ユーザー公開承認は維持。合格前のmainマージ、release、配布はしない。

## 独立研究評価（#620）

EG1–EG8、独立author/reviewer/scorer、認証・Gold-free custody、新規独立24問、8 shard/48枠、共通hostのEngine差分測定、全provider、正式first-scoreの要求を維持。既存private blocking findingsは未解決のまま。製品受入はこれらの認証の代用ではない。独立研究としてのF1、Engine単体改善率、第三者認定は未測定と明示し、製品リリースと別工程で扱う。既存v3/v4資産を保持し、新規汎用基盤の実装はしない。

## 現時点の状態

開発用12問は異なる修正版を通じ12/12完結、正式同一版比較ではない。unit 328 PASS/9 ignore、product contract 30 PASS/1 ignore。製品受入の新規case・資料/採点契約・旧版最悪試行上限・provider readinessは未完了。必要providerの範囲を無断縮小しない。次の工程は既存runnerを優先して24問の事前固定、両実binary準備、無料枠/transport契約の確認。追加モデル通信なし、product_quality_go=false、independent_quality_go=false、release_go=false。
