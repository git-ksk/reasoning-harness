# CLI 0.6.0 — 通常経路A1の初回実行確認（2026-12-11）

対象: [A/B棚卸し](reason-cli-0.6-inventory.ja.md)、Engine 0.8.0固定 (`cb86482ce60c42aa8bd174957525cf2192bfbc8f`)、作業base `71a0c087ea2d9452c07f1d904ca3c598f83c3ce2`。採用HOLD。Core・公開済みタグ・契約は変更しない。

## 観測

`candidate_json_tests::cli060_ordinary_source_path_characterization` は通常コマンドの `execute_natural_inner` を実際に呼び、`--file` 相当の一時ファイル、同一pair内の同一candidate/renderer応答、既存 `LiveGenerator::Test` を使用する。provider credential、外部HTTP、実モデルは使わない。サブプロセスCLIや実資料取得のE2Eではない。正/負pairで固定ファイルの対象・条件だけを変える。`--file` は既存仕様の untrusted_context（factsなし）を維持。候補が Known を提案しても hard fact を与えない。

| 条件 | observed finalization | model requests | final text |
|---|---|---|---|
| 正しい対象の一般提供情報 | RequiresVerification | candidate, final_answer | None |
| 別サービスの一般提供情報 | RequiresVerification | candidate, final_answer | None |
| 正しい有効化状態・削除操作 | RequiresVerification | candidate, final_answer | None |
| 異なる有効化状態・削除操作 | RequiresVerification | candidate, final_answer | None |

4/4の実行で `reasoning_candidate` と `final_answer_candidate` の2 schemaのみ。元観測と provenance が不変、answer_contextなし。未信頼proseを確定事実にしない現行仕様は正常。今回の固定資料経路ではv17/v30や出典付き翻訳の回答回復は確認できない。一般的な取得済み資料や全設定経路に同じ結果を外挿しない。これはmock characterization、独立品質評価・実F1ではない。既存の構造化された確定根拠の経路は別テストのまま保持。

Mac `cargo test --offline --locked -p reasoning-harness-cli --bin reason -- --test-threads=2`: 314 PASS, 0 FAIL, 9 ignored。新規1 test 内の4実行を含む。A3 Windows OAuthの旧lint修正（fb74a6a5）も復元、対象ファイルが公開CLI 0.5.5とbyte一致。実Windows strict Clippyの再確認は別途必要。

## 接続設計の境界（次の作業）

[ADR 0007](adr/0007-source-attributed-qualified-prose.md) に従い、通常のhard verificationとsource-attributed qualified proseを混同しない。

- `answer_context` は検証済みhard claimの出典表示を行う既存契約であり、これを緩めてproseを事実として受理しない。`--file` の出所の自動昇格、renderer文の採用、無条件の新モデルstageは禁止。
- 次に既存の固定captured-evidence取得とadmissionを利用した通常経路の正/負例を追加する。現行のsource/target/authority/bindingを誰が確定しているかを追跡し、対象・出典・版・UTF8 spanをホストが拘束できる範囲だけを候補にする。target policy の不明・hard verification required の場合は保持/保留する。
- その上で公開Coreの binding v5 / qualification v8 / effective v17 / materializer v30、既存 source-attribution proposal/assessment と canonical finalization を利用する限定host接続を検討する。モデルは拘束された候補・意味判断のみ。引用・出典の条件とauthority ceilingを保持。既存の予算、停止、usage、trace、取消、provider境界を通し、意味判定不成立や異なる対象は保留する。Coreの既存判定を独自heuristicで複製しない。
- 現行ユーザー出力、JSONの機械契約、session/replay/inspect、引用の不変性・改変拒否を確認。新しい互換性のある出力が必要な場合は既存policyに従い明示検討し、既存hard verdictやverified claimsへsource-only回答を混入しない。
- 最初の接続範囲を固定し、正例の回答回復・負例の保留、hard pathの非回帰、余分な呼出しなしを provider-free で確認してから品質評価Cへ進む。0.8.0の限定参考clientのスコアはCLIスコアにしない。

このPRはcharacterizationとA3修正のみ。A1の本接続、A2比較設計、Bの独立評価、実測、0.6.0採用・公開は未完了。

## A1 第2段階：実取得受入経路とCore接続試作（provider-free）

`cli060_source_path_tests.rs` は通常 `execute_natural_inner` に明示的な隔離configを渡し、既存 captured_evidence resolver、admission、investigation coverage、実 grounding/finalization を使用する。生成のみ scripted adapter。固定資料の6件（一般提供正例・対象違い・期限切れ・未登録出典・操作翻訳正例・操作主体違い）を実行。正例と対象違いの4件は `AppliedEvidence`、残り2件は `RejectedUntrustedEvidence`。全件のhard verdictはUnknown、現行表示はUnresolved。受入は意味的適用性や外部事実の正しさの証明ではない。

その実取得結果をtest-only bridgeへ渡し、明示host fixture policyの質問・target ID、実際のadmitted attempt、唯一のsource/evidence ID、完全Evidence SHA256、元のUTF8本文を拘束する。Core binding v5/qualification v8 request builder、parser、v30 materializer（内部v17）、source attributionの正規APIを使用。対象違いにも同じ楽観的意味判断を与え、Coreの拒否を確認。翻訳には既存proposal/独立assessmentの契約を使用（どちらも模擬応答）。

| case | 現行取得 | 試作限定回答 |
|---|---|---|
| applicable | AppliedEvidence | QualifiedPartialAnswer / citation 1 |
| wrong-platform | AppliedEvidence | Unresolved / citation 0 |
| stale | RejectedUntrustedEvidence | bridge対象外 |
| unknown-source | RejectedUntrustedEvidence | bridge対象外 |
| operation | AppliedEvidence | QualifiedPartialAnswer / citation 1 |
| wrong-operation-owner | AppliedEvidence | Unresolved / citation 0 |

正例の原文引用/日本語翻訳、既存hard claims・verification receipts・Evidenceの完全保持、artifact JSON再生で同じ限定回答、hard-verification-required/質問不一致/ledger hash不一致/出典改変/翻訳数値強化の拒否を確認。6件すべて期待通り。既存4件の未信頼file pathも不変。モデル外部通信0。試作内の意味応答は模擬であり、実モデル精度・独立採点ではない。

**本接続の未達境界:** 現行通常経路はmodel-proposed planを受理するだけで、host-owned target entity/relation/authority ceilingを一般質問に対して確定する経路がない。正規Evidenceへの変換で取得時刻の元フィールドが保持されず、source versionフィールドもない。試作はこれらを捏造せずNoneとし、完全本文span/ContextLocalに限定した。既存hard-verification状態を試作の限定回答で置換しない。本番化は明示されたtarget policyの契約、出典版/取得時刻の扱い、実model呼出しの共有usage/予算/取消/trace、通常表示とJSON/session/replayの整合を実装・検証してから。固定host policyを推測で自動作成したり、test helperをそのままproductionへ移したりしない。

## A1 第3段階：明示的な本接続preview

[出典限定回答preview](reason-cli-0.6-source-only-preview.ja.md)。`reason TASK --source-policy PATH --config PATH` に限定した実行経路を追加。単一captured sourceを正規admissionで受理し、明示host policyと本文hashを拘束。Coreの既存判定・引用/翻訳を接続した。通常hard回答は不変。単一資料/一問の明示opt-in以外の自動接続・セッション保存・実モデル測定・正式採用は未完了。新規unit 7件と実binary契約試験を追加した。
