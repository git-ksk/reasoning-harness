# Harness Engine 0.7.5 — 診断・評価基盤の成熟化

[English](engine-0.7.5-release.md)

**2026-12-04 正式公開済み。** Engine単独の通常ソースリリース。
[タグ `engine-v0.7.5`](https://github.com/git-ksk/reasoning-harness/releases/tag/engine-v0.7.5)、公開コミット `d401e05c8e2e7c88cc5fda3ee0adfbb6de50e5e9`（latest=false）。配布済みReason CLI
0.5.5 / Engine 0.6.1は変更しない。

- #642: 曖昧性のない単独数値の符号反転を、意味評価・回答確定の前に遮断。
  既存の意味評価権限、直接引用、範囲・混合符号の曖昧性、エラー契約を保持。
- #632/#633/#644/#645: 診断、評価チェックポイント、保存済み品質差分分析、
  リリース受入の確認機能を改善。
- #636/#641: 凍結証跡・必須CIを保持し、ワークフロー定義138本→18本。
  実行時間・費用削減の実証ではない。共通化の追加作業#656は別トラック。
- #465: 旧MCPのテスト専用フィクスチャ対策。runtimeと既存の必須直列
  テストは不変。過去の断続的な障害の個別原因には不確実性が残る。

限定L3：[初回run 47157903109](https://github.com/git-ksk/reasoning-harness/actions/runs/47157903109)
でGemini 3.5 Flash-Liteを使用。6組の合成出典ケースで両armとも正常4/4、
不正出力0。候補は不正2件をAPI呼出前に遮断。生成6→4回、2854→1904 tokens、
使用量記録完全、リトライ0。この限定比較は一般精度や独立認定の証明ではない。
[初回観測の保存証跡](../evaluation/engine075-signed-numeric-live-v1-results/README.md)。

#531/#620とCLI採用は別途HOLD。#634/#635は0.8.0予定。
追加実測の許可なし。最終候補CI 23/23、main CI 22/22、対象8イシュー完了、
個別公開承認を確認し同一ソースを正式公開。過去のタグと既存CLIアセットは不変。
