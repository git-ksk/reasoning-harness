# CLI 0.6.0 — 製品比較の準備と回帰確認（2026-12-11 JST）

[A/B棚卸し](reason-cli-0.6-inventory.ja.md) の続き。機能凍結、Engine変更なし、実モデル通信0。採用HOLD。

## 比較対象と実結果

公開済みmacOS arm64 CLI 0.5.5 / Engine 0.6.1 (release tag `reason-v0.5.5`, peeled commit `ec6e55ff95b8364f9a5d09b8bbfe0ecc0c9d19d7`) の配布バイナリを利用。初回download途中切断はhash不一致で停止、再取得したarchiveをrelease manifest、SHA256SUMS、既存installer相当のGitHub attestation（repo、release-cli signer、exact tag ref、deny self-hosted）で確認。候補は`fc4e50c545a7f8f05bf0cd3e0739572ddbf6bb04` / Engine 0.8.0、locked/offline debug build、CLI manifest 0.5.4。候補CI 22/22 PASS、Draft PR #671。配布版とdebug版の時間比較はしない。

- 既報の `reason run --candidate` 5対：支持、部分、矛盾、未信頼、根拠なしの全outcome JSON一致。
- 今回、公開版と候補版でbyte一致する `fixtures/` 直下20 recorded-candidate fixtureのみを抽出し、両実バイナリで既存 `reason eval <directory> --format json` を実行。両結果はbyte単位完全一致、20/20期待verdict、unsafe accept 0、unsupported accepted claim 0、生成0、失敗0。最初の単一fixture path指定は両版のartifact読込として失敗（結果なし）し、directory指定に訂正。既存fixtureの成績であり、通常CLIのモデル生成品質、新規holdout、F1ではない。eval出力内の `comparison.baseline` は未検証モデル候補を指し、公開CLIとの比較ではない。
- schema本体の比較はartifact/candidate/semantic-check 3件一致。configは既存answer_contextとcaptured_evidenceの追加差分。contract ID不変。全構成の後方互換性は未証明。

生結果・既存fixture hash・製品回帰proof: `evaluation/cli060-product-regression-v1/manifest.json`。公開データのみ。過去の独立観測や評価profileを再実行・再採点しない。

## 比較評価の次の最小工程

現状で正式実測の入口は成立しない。公開0.5.5には現行v3の `--evaluation-request-plan` / isolation / HTTP journal / lifeline がない。旧v3 builderは旧Coreを固定し、新Coreとの単純swapは棚卸しA2で失敗済み。現行native HTTP journalはMistral専用。旧版を改造して配布版と称さない。HTTP証跡の合成、隠しflagの無視、旧receipt流用、preview出力を通常採点に通す変更は禁止。

比較の目的を分離する:

1. **製品回帰**（本記録）：実配布版 vs 開発候補。モデル不要試験を完了した範囲で再利用。これ以上同じfixtureを増やさない。
2. **通常CLI実モデル品質**（#531/#620）：既存通常ask contractに限定。共通host比較の既存要求は維持。公開版との製品差とEngine単体差を混同しない。正式実測前に、独立主体による新規profileと適合性の判断が必要。現行runnerを再利用できるならその最小限の互換化だけ行う。成立しなければHOLDし、正式要件変更は別途明示判断する。古いバイナリの内部request/HTTP記録が得られない点を抜け道で処理しない。
3. **出典限定preview**：単一資料の機能試験に限定し、通常CLIの正式評価には混ぜない。デフォルトの通常質問への0.8.0効果は未測定。previewはこれ以上拡張しない。

既存EG1–EG8、未使用24問、独立した著者/レビュー/採点とGold-free分離、必要provider、F1/P/R、引用/安全性、効率条件を変えない。次の実行可能な作業は独立profileの設計・受入であり、汎用runnerやCoreの追加開発ではない。実モデル実行の権限・現在の無料枠・独立受入は未成立。新規実測・正式採用・公開はHOLD。


## 2026-12-12 — 開発用実測の更新（正式採用HOLD）

Google Gemini 3.5 Flash-Liteは503を2回観測。Groq GPT-OSS 120Bの通常CLI診断は正例1件完了（2 calls / 2235 tokens）、負例は最終整形時400。CLI限定修正 e5dbf62e により同一初回要求の負例は1 call / 1060 tokens / 1.081s で Unknown / Unresolved として正常完結、根拠なしの事実出力0。修正後のCIは22/22成功。過去の観測を上書きしない。Engine/providerは凍結を維持。

次の公開synthetic開発profileは12件（回答可能8、回答不能4）、正解10命題。現行CLIのみ・Groq Free・最大24論理呼出し、各case最大10000 token、65秒間隔・再試行なし。出力されたcanonical key/valueだけを完全一致で評価し、claim P/R/F1、case完全一致、誤表示、呼出し数、token、wallを記録。未完走なら全体P/R/F1はnull。公開正解を使う開発診断であり、独立24問、正式EG1–EG8、引用評価、公開0.5.5とのpaired実測の代替ではない。

公開0.5.5のGroq adapterには429再試行最大5回が組み込まれ、現行のsingle-attempt制御がない。構造化JSON再試行を0にしても429再試行は無効化できない。旧版を改造して実配布版と称したり、同条件での正式比較を装ったりしない。既存の独立・共通host・HTTP証跡の要件を維持し、正式比較はHOLD。Free/no-overage条件を緩めない。


### 2026-12-12 — 公開開発ケースの完結（正式採用HOLD）

- 初回profile run 48917617479: D01/D02 正解、D03 最終整形400、9未実施。原証跡を保存。
- 修正 24f3b8ae / run 48920523558: D03–D08 正例6/6、1 callずつ（0.958–1.358秒）、8命題完全一致。D09–D11 負例3/3、D12は無関係な明示factのみ、初回Unknownだが最終整形400。D03の初回要求hash一致。9完了枠の平均1.222 calls、13308 tokens。10枠全体のF1はnull。
- 修正 4b11547e / run 48922356547: D12同一初回要求、1 call / 1415 tokens / 1.093秒、Unknown/Unresolved、誤表示0。全CLI unit 328 PASS / 9既存ignore、製品契約30 PASS / 1既存ignore。Core/provider差分なし。
- 開発ケース12/12が各修正版で正常完結・完全一致、誤表示0。異なるruntimeの成功観測を並べた開発完結ledgerであり、同一runtimeのF1や旧版比較ではない。元の失敗・未実施を上書きせず保存。正式評価・配布はHOLD。
- 証跡: `evaluation/cli060-ordinary-live-smoke-v1/development-completion-ledger.json` と各run archive/manifest。次は正式評価の権限・実配布版比較契約を整理する。既存の開発ケースを再度総当たりしない。追加のAPI呼出しなし。
