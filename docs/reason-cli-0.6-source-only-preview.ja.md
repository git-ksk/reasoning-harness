# CLI 0.6.0 — 出典限定回答の接続preview

開発中（未公開・採用HOLD）。通常の `reason TASK` や既存のセッション契約は変えない。Engine 0.8.0の既存Core APIを使う、明示opt-inの単一取得済み資料用経路。

## 実行例

```sh
reason 'Is Quartz 5.3 generally available on Nimbus Cloud?' \
  --source-policy source-policy.json --config captured-config.json --format json
```

`source-policy.json` は `schema_version: reason-source-only-policy-v1`、`source_only: true`、`target_id`、TASKと完全一致する `question`、`entity`（`canonical_id`、`canonical_name`、任意 `aliases`）、`relation`（既存Core enum）、`source_id`、`evidence_id`、本文UTF-8 bytesの小文字hex SHA-256 `source_sha256` を明示する。任意の `output_language` は `ja` または `en` の翻訳指定。指定なしは原文引用。`source_only` は外部事実の確定を要求しないことの明示であり、モデルが決めるものではない。

`captured-config.json` は既存 `reason-config-v1` の `run`（provider/modelと任意予算）および `resolution.investigation` 内の `captured_evidence` capability 1件、記録1件。read_only=true、factsなし、supported_fact_keysなし、source/evidence IDと本文hashの一致、既存admissionによる出典allowlist・権限・scope・時刻の受入が必要。評価時点は明示configのsnapshot evaluation timeであって現在時刻とは限らない。source_versionは本文SHA-256（出版社の版番号ではない）、retrieved_atは受入済み取得記録の値。URLや版情報を推測しない。複数資料、hard-verification用設定、他resolver、--file、明示fact/hypothesis、セッション、旧評価用実行モードは併用不可。ユーザー/プロジェクトconfigの自動mergeをしない。取得済み資料の本体だけを利用し、外部再取得はしない。

## 判定・予算・出力

既存captured resolverと正規admission/groundingを再利用。受入拒否はprovider初期化前に停止。受入後のbinding v5とqualification v8、v30（内部v17）で適用性を判定。原文引用は2論理call、翻訳は最大4（独立transform assessment必須）、意味不成立・強化は保留。既存provider/usage tracker/diagnostic trace/取消を再利用し、single-attemptを指定。スキーマfallback・意味再試行なし。1stage最大1024出力token/120秒。ユーザー指定の既存予算がさらに制限し、合計tokenはprovider報告値に基づく既存チェック（全入力の事前予約を保証するものではない）。未完了/不正応答・不明usage・model不一致は停止。取消・timeout時は通信中usageを完全値としない。

JSONは通常envelope `reason-cli-output-v1` / command askの中の独立 `reason-source-only-output-v1`。`hard_verdict` はUnknown、`hard_finalization` は元のまま。`qualified` が出典限定回答（QualifiedPartialAnswer）または保留、`artifact` はsource attribution付き、`acquisition` は元の受入結果、`usage` は実観測。人間向けも外部事実未確定・snapshot評価時点を明示。通常のhard claim、verified receipts、既存output contractを昇格・変更しない。保存済みartifactのCore再finalizeで同じ限定回答を再現するが、署名済み証跡や改ざん不能な外部事実の証明ではない。

## 現在の受入範囲

ローカルprovider-freeで原文引用・翻訳正例、対象違い、期限切れ、未登録出典、hash/対象/権限不一致、翻訳強化、否定assessment、制御文字、予算切れ、壊れたJSON、provider失敗、finish/model不一致、取消を確認。実binaryで受入拒否・JSON・セッション併用拒否を確認。正式採用・独立F1・実モデル評価・複数資料・自動target policy・通常質問への既定適用・セッション保存/継続は対象外。これらは完了と扱わない。公開CLI 0.5.5も不変。

## セルフレビューと適用範囲（2026-12-11）

現行previewの責務は「明示host policyと単一admitted snapshotを既存Coreへ渡す」だけ。別の意味判定・汎用評価基盤を追加しない。通常のhard verification pathとsessionは維持する。通常質問への自動適用、複数資料の競合・全体充足性、target policy自動生成、session continuationは未検証の別スコープ。今回の正例だけでCLI 0.6.0採用GOとはしない。原文引用はhost指定の全snapshotを用いるため、関連性の判定が全命題の充足性を証明するわけではない。実運用ではoperatorが対象と局所資料を固定する。JSON消費側は文字列から引用を再抽出せず、構造化された `qualified.source_attribution.citations` を参照する。source hashは本文同一性であり、configの署名や出典実在性・時刻の独立証明ではない。providerのmodel ID完全一致は意図したfail-closed条件で、aliasが返るproviderでは未実測の互換性制約となる。

レビュー修正: 明示モードでは追加stdin（空以外）を拒否し、`-`をpolicy/config fileと扱わない。人間向けcanonical textは全行に引用境界を表示し、CLIのdisposition/citation recordsと分離する。診断traceの出力先と既存recorderが使う.tmpを事前確認し、既存ファイル・symlinkの上書きを拒否する。既存recorderの書込方式自体は変更しないため、同じ出力先を同時に操作する外部processとの競合耐性までは保証しない。

次はこのpreviewの回帰結果を保持し、A2/Bの実製品比較設計・独立評価準備を優先する。一般通常CLIへの接続は、実際の取得経路でhost-owned policyを確定できる範囲の設計を別途レビューしてから。独立品質・実モデル通信・公開は依然HOLD。
