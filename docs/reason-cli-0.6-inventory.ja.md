# Reason CLI 0.6.0 — A/B 棚卸し初回（2026-12-11）

[現行ロードマップ](reason-cli-0.6-roadmap.ja.md)。read-only source/CI audit と一時ソースでの provider-free compile probe。既存の正式ゲートは不変。実モデル通信0、採用HOLD。

## 固定座標と差分

- 公開済み `reason-v0.5.5`: annotated tag object `daa740a21b2ed6fa811fe4b4f67ff681998edbf6`、実ソースcommit `ec6e55ff95b8364f9a5d09b8bbfe0ecc0c9d19d7`（Engine 0.6.1）。今後のruntime pinにはpeeled commitを使用する。
- Engine評価候補 `engine-v0.8.0`: commit `cb86482ce60c42aa8bd174957525cf2192bfbc8f`。source CLI 0.5.4 / Core 0.8.0 / providers 0.4.2（locked cargo metadata確認）。公開CLI tagのcommitは候補の祖先だが、merge時のファイル内容保持を保証しない。
- `git diff --stat reason-v0.5.5 engine-v0.8.0 -- crates Cargo.toml Cargo.lock`: 82 files, +51903/-7176 lines（core/provider/research/testを含む）。通常CLI srcだけでも20 files, +15884/-2096。単なるversion bumpではない。provider、machine contracts、session、UXの製品差分を別途確認する。

## 必須対応と確認事項

| ID | 優先 | 観測・判定 | 次の限定作業 |
|---|---|---|---|
| A1 | P0 | 通常CLIへの0.8.0実測経路の到達性未証明。`main.rs:run_standard_grounding` は既存 EvidenceQualificationPass 等、`execute_natural_inner` / `run_natural_investigation` は通常CLI経路。v17/v30、source-attribution transform assessment の直接呼出しは通常CLI srcで見つからず、評価用bin/examplesに存在。静的調査であり全間接呼出しの実証ではない。 | 正/負例のmock provider・固定資料で実 `reason` の到達性、表示、引用、保留を確認。必要なCLI wiringのみ。Core変更や一律追加stageは行わない。評価候補用wiringは正式採用/公開と区別。 |
| A2 | P0 | 現行host＋公開0.6.1 Coreの単純置換はコンパイル不能（下記）。旧builderのARMSは旧候補ab3c632 / baseline4abee90固定、旧#552 patch。 | 新規prospective profileを最小限で作る。製品比較（実公開版 vs 統合候補）と共通hostのEngine差分比較を分離。共通host互換化が必要なら意味挙動/安全性を保持する限定adapterを別レビュー。成立しなければEngine単体効果は未測定とする。 |
| A3 | P1 | doctorのWinGet alias修正はファイル完全一致。Windows OAuth browserの旧Clippy修正fb74a6a5は戻っている（`mcp_oauth.rs:open_browser` の needless return/semicolon）。実Windows再lintは未実施、実行時障害とは扱わない。 | 修正差分を復元し、Windows Rust1.88 strict Clippyを対象経路で確認。公開済み資産は変更しない。 |
| A4 | P1 | fresh-install-acceptance のCLI座標検査は `(major, minor)==(0,5)`、0.6.0では拒否される。governanceのreviewed gateも厳格固定。release-cliのreason-v namespaceは0.5以上を受け付ける。 | D/Eで0.6.0専用の座標・governanceテスト更新。旧0.5.5 maintenance laneは歴史専用のまま。新配布基盤不要。 |
| B1 | P0 | v3/v4/v6の実装資産は再利用可能だが、旧live profileは旧座標・履歴に固定。CIは新ソースのoffline controlを検証済み。 | 既存builder/ledger/http/review/scorerの再利用範囲を固定、新しいlive routeを必要最小限に設計。旧profile、tag、receipt、gold、scoringは改変/再開しない。 |
| B2 | P0 | #620の独立holdout重大2件、未使用24問、独立author/reviewer/scorer、正式署名・Gold-free custody、EG1–EG8は未達。 | 許可された独立主体で私有修正、別版の事前固定と認証。ユーザー判断/明示承認が必要な部分を分離。自己採点で独立PASSにしない。 |
| B3 | P0 | 現在のprovider readiness・日次quota/課金・必要provider全観測は未確認。旧実測に欠測・停止あり。 | 新profile確定後に無料/超過課金なし、上限、初回観測契約を確認し別途実行承認。Mistral/Google/Groq等の既存要求を無断削除しない。 |

### A2 実コンパイル確認

`git archive engine-v0.8.0 Cargo.toml Cargo.lock crates` を一時ディレクトリに展開し、Coreのみ `reason-v0.5.5^{commit}` の完全な0.6.1へ差替。lockのcore versionのみ変更した `cargo check --offline --locked -p reasoning-harness-cli --bin reason --jobs 2` はlock更新要求で失敗。scratchでoffline lock更新（coreのsha2依存削除のみ）後に同じcheckを実施しexit101、5 errors。`try_local_answer_safety_gate` 不在 E0425 ×4（3607/4396/5369/5417）、`GroundedResolutionRuntime::run_with_pending_investigation` 不在 E0599 ×1（3334）。現行hostへの無変更の旧Core swapは不可。旧#552 patchを追加すれば通るとも未確認。既存安全ゲートの削除で解消しない。正規ソース・lock・tagは不変。

## 再利用する資産・再開発しない項目

| 対象 | 証跡・現在の扱い |
|---|---|
| Engine 0.8.0 | [受入記録](engine-0.8.0-release.ja.md)、28/28限定構造評価、68応答再生。通常CLI品質へ転用しない。 |
| #608/#613/#575/#520 | CLOSED確認。修正済みfixtureを再利用、#520独立安全受入のみ別ゲート。#666未解決。 |
| #632/#633/#634/#635/#636 | CLOSED確認。診断、checkpoint、責務分離、コスト調査、CI整理の重複開発なし。 |
| #506 | CLOSED。doctor修正保持、A3のlint差分のみ確認。 |
| v3 / normal_v4 | `normal_v3` private ledger, native_http, native_admission, native supervision, review_auth, score; `normal_v4` v5/v6 shard/aggregate/tag gate。0.8.0 main CI run48775387174 job149949819281のログ: v3 246 tests (244 PASS,2 SKIP)、v4 39 tests (38 PASS,1 SKIP)。既存実装のoffline検証は再利用可、実運用合格は未達。 |
| 製品試験 | 同じmainでci/cli-platform-smoke/lifecycle/credential-store/fresh-install全22/22。OS4種、package4種など既存laneを利用。実release版0.6.0受入ではない。 |
| 旧実測・独立評価 | 旧v1/v2/v3/v5/v6・holdoutはそのまま保持。#531/#620の新規品質ゲート未達。旧構造評価や部分観測を正式F1に昇格しない。 |

## 次の工程と停止条件

1. A1: 通常CLI実経路のprovider-free controlsと到達性検証。A3差分を修復する小規模CLI修正案。A2比較設計を整理するが、共通host互換化のためにEngineを改造しない。
2. B1: 現行評価profileの必要差分を一覧化し、既存runnerを再利用。B2の独立主体・私有holdout・正式権限の実作業とB3は別条件。正式ゲートの変更はユーザーの別判断。
3. 既存の品質閾値を変えずCを計画。D/Eはformal GO後。新規汎用評価基盤、cloud/VM、暗号基盤、無関係な依存更新、追加Engine研究、無承認実モデル通信は対象外。

A/Bの棚卸し初回は完了。実際の通常経路到達性、共通host互換化、独立評価の準備は未完了。HOLDのまま。

**A1初回実行確認・A3修正:** [通常経路の観測・接続境界](reason-cli-0.6-ordinary-source-path.ja.md)。4件のmock通常経路、314 unit PASS/9 ignored。A1本接続は未実装、A3 Windows実機lintは未確認。
