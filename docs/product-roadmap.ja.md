# 製品ロードマップ: Reason CLI / Harness Engine

**2026-12-11 — Engine 0.8.0 正式ソース公開完了：** [engine-v0.8.0](https://github.com/git-ksk/reasoning-harness/releases/tag/engine-v0.8.0) (`cb86482ce60c42aa8bd174957525cf2192bfbc8f`). 両モデルの限定構造評価7/14→14/14、根拠なし表示0、PR CI 23/23・main CI 22/22。#634/#665/#635完了（コスト最適化はno-op）、#666の実資料残課題はMilestone #18へ移管、Milestone #15完了。独立認定・CLI採用はHOLD。 [Acceptance](engine-0.8.0-release.ja.md).

**2026-12-07 — Engine 0.7.6 ソース公開完了・ロードマップ整理：** [engine-v0.7.6](https://github.com/git-ksk/reasoning-harness/releases/tag/engine-v0.7.6)（`741b7b37aa5bf3e5b23ec28472e8637887546ec2`）。#658/#664完了、Milestone #17完了。限定開発評価に基づく公開で、研究上のHOLD_UNPAIREDと独立認定・CLI採用HOLDは不変。

**2026-12-04 — Engine 0.7.5 ソース公開完了：** [engine-v0.7.5](https://github.com/git-ksk/reasoning-harness/releases/tag/engine-v0.7.5)（`d401e05c8e2e7c88cc5fda3ee0adfbb6de50e5e9`）。[リリースノート](engine-0.7.5-release.ja.md)／Milestone #14完了（8/8）。限定L3初回観測PASS（正常4/4、不正出力0、送信前遮断2件、生成6→4回）。PR CI 23/23・main CI 22/22 PASS。CLI 0.5.5 / Engine 0.6.1は不変、独立認定・CLI採用は別トラック。

**2026-12-02 — Engine 0.7.4 ソース公開完了：** [engine-v0.7.4](https://github.com/git-ksk/reasoning-harness/releases/tag/engine-v0.7.4)（`40491cf7c0d24bd64cabf2748d3efee09c7a1c6c`）。限定開発評価は0.7.3の2/8から8/8（既存6件の厳密な再生＋新規2件、独立認定ではない）、誤採用0。次はMilestone #14の診断・評価基盤。CLI 0.5.5 / Engine 0.6.1は不変。

**2026-12-01 — 次期Engine 0.7.4計画：** [0.7.4ロードマップ](engine-0.7.4-roadmap.ja.md)／[Milestone #13](https://github.com/git-ksk/reasoning-harness/milestone/13)。#608/#628の発売根拠過剰拒否と#575の日英操作意味判定を限定修正。共通安全性・性能・互換性を検証し、独立品質認定・CLI採用は別トラック。#613は修正完了としてクローズ済み。

**2026-12-01 — Engine 0.7.3 ソース公開完了：** [engine-v0.7.3](https://github.com/git-ksk/reasoning-harness/releases/tag/engine-v0.7.3) をEngine単独の正式ソースリリースとして公開（`4903cb6fb992eda988897e20ce911060ed97a395`）。固定R5の開発評価は24/24実行、厳密正答23/24、保守的Precision 94.12%、Recall 100%、F1 96.97%、無効引用0/36、安全性違反0、残る1問は安全な保留。#624/#625とテストのみの#626を完了、最終main CI 5/5成功。R5測定後のruntime変更なし。独立認定（#620/#531）、他provider受入、CLI採用はHOLDのまま（従来の独立Precision 95%基準はこの開発評価では未達）。公開CLI 0.5.5 / Engine 0.6.1は不変。次は新規独立受入、その合格後に専用CLI統合・配布工程。以下の過去の記録・判定は変更しない。

**2026-10-31:** Mistral通常48件の[実run41061954114](https://github.com/git-ksk/reasoning-harness/actions/runs/41061954114)は2完了・1失敗・45抑止で停止。20 HTTP / 20,293既知tokens、unknown usage 0。原因はモデル再生成の不正JSONで、現v2の停止規則どおり。全量F1は未測定のまま[独立RCAと結果](../evaluation/cli-normal-real24-development-v2-results/README.md)を保持する。次は[新しい測定契約](cli-model-output-measurement.md)に従い、型付きモデル本文失敗を個別の品質invalidとして観測できるようCLIと次期profileを修正する。negative invalidをTNにせず、invalidがあれば品質GOにしない。旧v2を再開・再分類せず、新source/runtime/独立確認後に新Mistral48件・F1へ進む。補助APIはモデルなし、Groq/Google新実行・CLI採用は保留。

**2026-10-30:** 入力サイズで止まった通常CLIを[#569](https://github.com/git-ksk/reasoning-harness/issues/569) / [PR570](https://github.com/git-ksk/reasoning-harness/pull/570)で修正し、独立source確認・CI22件成功後に`d61d7b8`でマージした。実保存要求は情報を落とさず13,365→11,186bytes（fallback13,683→11,015）。同一host`54eee37`を両Engineへ適用する[通常v2準備](../evaluation/cli-normal-v2/README.md)を別に作成し、v1 source・workflow・receipt・rawは保持。v2準備[PR571](https://github.com/git-ksk/reasoning-harness/pull/571)も独立source確認・CI5件成功後にマージ済み。最初の[run40924323574](https://github.com/git-ksk/reasoning-harness/actions/runs/40924323574)はproof作成で停止した記録を保持し、出力形式だけの修正[PR572](https://github.com/git-ksk/reasoning-harness/pull/572)を独立確認・CI5件成功後にマージ済み。新しい[run40928520250](https://github.com/git-ksk/reasoning-harness/actions/runs/40928520250)は両Engineビルド・全offline controls・既存proof・archiveまで成功し、実イメージの正式独立確認はPASS。新Mistral接続確認は1GET/200/生成0、真正receipt03b86beの48件plan・予約callbackも独立HTTP0確認PASS。実行条件を固定し、評価記録PRのCIと並行して通常48件を起動する。次は実runtime/image/proof受入→新readiness/receipt→Mistral48jobs・新F1。旧runは2完了/1失敗/45抑止で全量F1未測定、新モデル実行・新規独立精度受入・CLI採用は未完了。

**2026-10-29:** #566は[PR567](https://github.com/git-ksk/reasoning-harness/pull/567)で修正・独立source確認・CI22件成功後にマージ済み。通常評価の[PR565](https://github.com/git-ksk/reasoning-harness/pull/565)もマージし、実run由来の採点結合と起動前のimage照合を独立source確認した。次は[実AMD64 runtime](https://github.com/git-ksk/reasoning-harness/actions/runs/40787270979)の独立受入→Mistralの新F1。モデル呼出し・新F1・新規独立精度受入は未完了。

**2026-10-28:** CLI修正は[PR561](https://github.com/git-ksk/reasoning-harness/pull/561)でマージ済み、局所独立レビューとCI22件成功。Mistral専用の通常48jobsは[PR565](https://github.com/git-ksk/reasoning-harness/pull/565)で準備中。過去の観測を新runへ混入させない採点由来の結合を修正して再レビューする。補助APIのモデルなし確認は完了、新F1と独立本評価・CLI採用は未完了。

<!-- ordinary-cli-policy-20261026-start -->
**次の評価方針（2026-10-26・ユーザー承認）:** [通常CLI中心の計画](engine-073-cli-evaluation-plan.ja.md)へ整理。通常CLIは実モデルによるF1/P/R・安全性・引用・非退行・効率、補助APIはモデルなしの仕様/権限/改変/再現性/互換性で確認する。旧helperモデル連携F1 0.400000は参考として保持し、API単体やCLI採用の必須スコアにしない。まず補助APIの独立オフライン確認とMistral保存ログの原因調査、必要な修正後に通常CLIだけを再測定する。Geminiの23問0.933333は参考基準内だが、最終候補の全24問と新規独立受入は未完了。Groq保留・採用判断保留。旧v2の条件/結果は不変。
補助APIのモデルなし独立契約確認はPASS。Mistral通常の保存48出力を診断し、計画上限/IDとcandidate形状の不備を#562/#563で修正・独立確認中。新F1は未測定。
<!-- ordinary-cli-policy-20261026-end -->

<!-- real24-v2-current-start -->
**2026-10-26 現在:** [実API比較v2と独立初回F1](cli-paired-real24-v2-20261026.ja.md)を記録。Mistral・Googleは各72jobs完走、192新観測を独立注釈し凍結採点を一度実行した。helper case F1は両社0.222222→0.400000（Precision1.000/Recall0.250）で未達。Google通常の参考23問F1は両arm0.933333、Mistral通常は15/13問と欠測集合が異なり全件改善判定不可。通常欠測22行を保持し全件F1はnull。captureの再取得/空イベント修正は限定独立PASSで、元測定へ混入させない。Groq保留、新規独立accuracy0、Engine公開・CLI採用NO_GO。
<!-- real24-v2-current-end -->

**2026-10-25 時点:** [PR555](https://github.com/git-ksk/reasoning-harness/pull/555)は限定独立レビューPASS・CI22/22成功後にmainへマージ済み。PR556の初回独立レビューで評価器の3点（保留回答の表示昇格を許容、keyless対象の拒否、旧preflight期待値）を確認し、修正source `552a6d7`は限定再レビューPASS。Linux両armの10バイナリ、取得・引用を含む実CLI17経路、provider計測18経路、評価器51検証、停止/予約/再開拒否7経路、registry一致を確認した。[Linux記録](../evaluation/cli-repair-paired-v1/linux-checkpoint.json)。

[GitHubの比較環境構築も完走](cli-paired-runtime-checkpoint-20261025.ja.md)。次はplanner上限を含む後継profile・新しい実行receipt・最新readinessを独立確認し、既知24問のF1/P/R/引用/効率を測定する。新API・新accuracy問題・F1再採点は今回0、元成績は不変。ownerよりMistral再開可能の連絡あり。Mistral/Googleは新しいreadiness・receiptを固定後に開始し、Groq保留と新規独立受入・Engine採用のゲートを維持する。

**2026-10-24 時点:** PR551・[PR552](https://github.com/git-ksk/reasoning-harness/pull/552)はマージ済み。比較準備で再現した「未取得の同一命題の資料候補があると回答全体が失敗する」不備は[#553](https://github.com/git-ksk/reasoning-harness/issues/553) / [PR555](https://github.com/git-ksk/reasoning-harness/pull/555)で修正し、CI22/22成功。修正後の独立レビューは担当の利用上限で未完了のためDraftを維持する。

[次の共通CLI比較の準備](../evaluation/cli-repair-paired-v1/README.md)を保存。両Engineに同一の取得制御パッチを適用したローカルビルドと、外部APIなしの接続17通り・評価器44件を確認した。これはF1改善の証拠ではなく、元の採点は不変。最終Linux環境・独立レビュー・API残量・実行条件の固定後に、既知24問の開発測定へ進む。新規独立受入とCLI採用は別途。Mistral/Groq保留を維持し、Googleも新しい実行条件は未確定。詳細は[準備記録](../evaluation/cli-repair-paired-v1/offline-checkpoint.json)。

**2026-10-22:** PR551はmerge済み。次は[#491](https://github.com/git-ksk/reasoning-harness/issues/491) / [PR552](https://github.com/git-ksk/reasoning-harness/pull/552)で、実測された取得の早期終了と未確認対象の消失を限定修正する。[範囲](acquisition-coverage.md)。F1改善は未測定。

**2026-10-21 部品修正:** [#550](https://github.com/git-ksk/reasoning-harness/issues/550) / [PR551](https://github.com/git-ksk/reasoning-harness/pull/551)で、通常CLIの条件・引用・未確認入力を最終表示まで保持する。[契約と範囲](cli-answer-context.md)。保存ログの表示確認で元F1は変更せず、別途固定した対照測定とEngine採用の判定を残す。

日本語 | [English](product-roadmap.md)

これは**これから進む方向だけを読むためのroadmap**です。releaseごとの詳細な実装台帳は[Product roadmap history](product-roadmap-history.ja.md)へ保存しました。

現在は、CLI product UXとreasoning / correctness changeを分離しています。CLIが使いやすくなったことを、reasoning engineが変わったことと混同しないためです。

## 現在のバージョン座標

```text
公開済みsplit CLI:
  Reason CLI 0.5.5
  Harness Engine 0.6.1

最新の独立Engine source release:
  Harness Engine 0.8.0 (`engine-v0.8.0`)

直近完了した統合:
  Reason CLI 0.5.4 -> Harness Engine 0.6.1 (#484)

最後のunified historical release:
  Reason CLI 0.4.2
  Harness Engine 0.4.2
```

`v0.4.2`が最後のunified historical releaseです。split CLI lineは`reason-v0.5.5`（Harness Engine 0.6.1）まで進み、CLI / Engine / machine-contract identityは独立して進みます。`reason-v0.5.2`はEngine 0.4.2のままimmutableで、`reason-v0.5.3`が独立release済みEngine 0.5.0をadoptしました。[バージョニング](versioning.ja.md)を参照してください。

## 次の開発 — 意味判定・推論効率と製品化

- [Milestone #15](https://github.com/git-ksk/reasoning-harness/milestone/15) — **完了**。Engine 0.8.0正式公開。#634/#665/#635完了、#666の一般実資料残課題は#18へ移管。コスト削減は未実証。
- [Milestone #16](https://github.com/git-ksk/reasoning-harness/milestone/16) — Reason CLI 0.6.0。#531/#620の独立・provider品質受入後、#637で専用統合・互換性・配布検証。0.8.0の公開は独立受入合格やCLI採用を意味しない。 [CLI 0.6.0詳細ロードマップ](reason-cli-0.6-roadmap.ja.md)。
- [Milestone #18](https://github.com/git-ksk/reasoning-harness/milestone/18) — バージョン未確定の条件付き研究#486/#488/#489/#491/#666と任意の基盤改善#656。リリース必須条件ではない。旧#10/#12は移管による管理上の完了で、受入合格ではない。

[L1–L4検証方針](engine-validation-policy.ja.md)を維持。後継の意味判定変更はL1/L2再現と観測前の受入条件固定から始め、必要に応じL3/L4を実施する。実モデルは別途明示承認・最新の無料枠確認が必要。未承認実測・凍結評価の再実行・有料fallbackは禁止。公開は自動ではない。

### 旧計画の記録（2026-10、現行方針ではない）

[#531](https://github.com/git-ksk/reasoning-harness/issues/531)／[Milestone #12](https://github.com/git-ksk/reasoning-harness/milestone/12)で、**実資料の0.6.1/0.7.2比較 → 必要な修正 → 新規再評価 → CLI採用 → 正式配布**の順に進めます。公開済み0.7.2に現在形の撤回・非実在の判定漏れが再現したため、#520を再オープンし、CLI採用はNO-GOです。#488/#489は測定で必要性が確認できた場合だけ実装します。#491の取得制御に限る実測不備はPR552で対応し、広い新機能と新規受入の条件はOPENのままです。

通常回答と明示有効化した補助APIは別集計です。[開発用v2/v3の初回3社比較](engine07-realworld-development-results.ja.md)を実施しましたが、両評価は不合格・測定不十分です。通常回答の改善は未確認、補助表示はMistral・Googleで各2件増加。Groqは日次quota枯渇中のため追加起動を止めています。#535の診断保持修正、停止制御の新runnerへの組み込み、#520の後継修正、新しい独立受入が残ります。採用は1/6（比較記録のみ）。公開CLI0.5.5 / Engine0.6.1と#506の配布受入は別工程です。

## 製品目標

Reasoning Harnessはgeneral-purpose agent frameworkより意図的に狭いproductです。

> ユーザー・開発者・automationが低摩擦でAIを使える一方、factual outputの境界はmodel confidenceではなく、Harness管理のevidence、verification、uncertainty、failure semanticsで決まる。

中心ルールは変わりません。

```text
model proposes
Harness verifies / qualifies / abstains
```

### Engine 0.6.1正式採用 — Reason CLI 0.5.4 (#484)

独立acceptance済みEngine 0.6.1を新しいCLI 0.5.4で配布します。署名provenance、更新とrollback時の明示Engine-change許可、既存CLI 0.5.3のimmutabilityを維持します。

## トラックA — Reason CLI 0.5.x: 一般利用向け製品化

**現在の公開pairは`reason-v0.5.5` / Harness Engine 0.6.1。** 以前の`reason-v0.5.3`はEngine 0.5.0、`reason-v0.5.2`はEngine 0.4.2のままimmutableで、#455・#484が別々のCLI coordinateでadoptionを完了しました。

base `reason-v0.5.0` と0.5.1 / 0.5.2 patch lineはEngine 0.4.2でrelease済みで、`reason-v0.5.3`はaccepted Engine 0.5.0を配布し、`reason-v0.5.4`ではEngine 0.6.1を配布しています。P0 release gateと#455 Engine adoptionは完了しました。#375 P1 distribution acceptance条件も検証済みです。Homebrew 0.5.3の実機testはPASSし、MicrosoftはWinGet package `git-ksk.Reason`（最新0.5.4）を公開、Windows実機でのfresh installもPASSしました。`doctor`のlink検出補正は別途#504で追跡します。

underlying authority semanticsを変えず、`reason`を成熟したterminal productとして使える状態にします。

### フェーズ1: インストール / trust / 最初の回答

- Rust/Cargo不要のnative installer;
- release integrity、必要なsigning / notarization;
- update / explicit rollback / uninstall lifecycle;
- executable / authority-bearing local configへのproject trust;
- OS-native secure credential storage;
- `reason auth`とguided `reason setup`;
- provider / model discoveryと明示default選択。

### フェーズ2: 日常的なターミナルUX

- 引数なしinteractive mode;
- simple continue / resume / session selection;
- crash / concurrency-safeなmanaged session store;
- verified / qualified / unresolvedが分かる表示;
- provider usageとenforceable budget visibility;
- discoverable config command;
- progress / retry / cancellation UX;
- shell help / completionとaccessible terminal rendering。

### フェーズ3: 外部情報取得UX

- unrelated ambient secretを渡さないsubprocess environment isolation;
- guided read-only MCP add/list/inspect/test/remove;
- local path安定後のsecure remote MCP / OAuth lifecycle。

MCP / resolver outputは引き続きacquired dataであり、correctness authorityではありません。

### フェーズ4: 診断 / 復旧

- `reason doctor`;
- credential / model / quota / network / config / trust / MCP / session / updateのactionable error;
- silent execution-identity switchをしないprovider/model retirement・fallback policy;
- insecure bypassを勧めないproxy / custom-CA / headless diagnostics。

### フェーズ5: 新規インストールでのリリース判定 — 完了

`reason-v0.5.0`は、supported platformでinstall、project trust、setup、secure credential、first answer、interactive follow-up、session resume、diagnostics、local privacy、subprocess secret isolation、update/rollback/uninstall、既存JSON automation compatibilityまでacceptanceした後にtagしました。このgateは0.5.x patch lineでもregression coverageとして維持します。

完全なP0/P1 issueとacceptance matrixは[Reason CLI 0.5.0 ロードマップ](reason-cli-0.5-roadmap.ja.md)を参照してください。

### Harness Engine 0.5.0 adoption — 完了（#455）

`reason-v0.5.3`を **Reason CLI 0.5.3 / Harness Engine 0.5.0** として公開済みです。adoptionは`reason-v0.5.2`のimmutabilityを維持し、Engine semantic workを再開していません。

- release manifest / provenanceはCLI 0.5.3、Engine 0.5.0、merge commit `e9148c737c6f9bf29ce7c9258d549f5c526dfb4a`をbinding;
- supported-platform package candidate / installer / no-Rust consumer / lifecycle / credential-store / CLI smoke gateはPASS;
- live `reason-v0.5.2` -> `reason-v0.5.3` updateと`reason-v0.5.3` -> `reason-v0.5.2` rollbackはいずれもEngine transitionを表示し、`--allow-engine-change`なしではfail closed;
- explicit consent付きupdate / rollbackは公開済みprovenance-verified release間で成功;
- Engine 0.5.0 frozen evidenceは変更なし。

## トラックB — Harness Engine 0.5.0: 検証付き調査の有用性 — 完了

reasoning / correctness behaviorへ影響しうる変更はこのtrackで扱い、fresh evidenceを要求します。

現在地と順序:

- **#248 finalization / grounding — 完了:** PR #435をmergeし、fresh frozen `issue-248-finalization-e2e-v2`で3/3 case、correctness-boundary violation 0、session external-call replay 0を確認;
- **#247 evaluator semantics — 完了:** frozen v11でpath observability / product utility / hard correctness / operational completenessを分離し、frozen v9はrescoreしていない;
- **#282 repeated-trial planner reliability — 完了:** frozen `planner-reliability-v1`は両routine providerでprimary 5/5 trialを完了。Mistral strict planner successは5/5、Googleはinadmissible action proposal 1仰が安全にrejectされ4/5、correctness-boundary violationは0;
- **#283 deterministic Harness-owned action materialization — 完了:** accepted candidateでmechanically safeなexact-key read-only action materializationをHarness control flowへ移し、`reason-investigation-intent-v1` / `target-intent-materialization-v1`を採用。frozen v3 adoption evidenceでarchitecture-path gateをPASSし、authority / finalization semanticsは変更していない。
- **#443 initial Engine 0.5 final cross-model acceptance — 完了:** fresh `engine-0.5-final-v2-freeze`でaccepted baselineを確立;
- **#445/#446/#450 final hardening — 完了:** finalization correctnessとplanner target-recall utilityを分離し、explicit-fact session correction continuityとmechanically uniqueなadmitted exact-fact materializationをHarness controlへ決定論化。verification authorityは弱めていない;
- **#452 final-v3 / versioned release closeout — 完了:** `engine-0.5-final-v3-freeze` canonical run `35457038163`で独立required 6 row・fresh 18/18 case PASS、correctness-boundary violation 0、session external replay 0;
- **Versioned Engine release — 完了:** `engine-v0.5.0`は`4fd6acc85511f286fd6b2f7c9439665b7819206a`を指し、`reasoning-harness-core`は0.5.0をreport。milestone #4はopen issue 0でclosed。

Engine 0.5.0はclosed release baselineで、Reason CLI 0.5.3からdistributionされています。今後のsemantic Engine workは新たに測定されたgapと新しいEngine identityを要求します。完了済み#455 adoptionは0.5.0 evidenceをreopen / rewriteしていません。

## トラックC — Harness Engine 0.6.0: target-local evidence semantics — release完了

Engine 0.6.0は、Engine 0.5.0やfreeze済みhistorical observationを書き換えず、実測production-gap sequence #461 -> #462/#468 -> #463をpromotionします。

- **#460 structured-output transport helper:** bounded JSON-Schema -> JSON-object fallbackはtask/budget identityを維持し、evidence/authorityを生成しない。
- **#461 evidence need:** independent holdout run `35965160995`でMistral + Google 26/26、correctness violation 0、utility miss 0、provider failure 0。
- **#462/#468 relevance + relation:** final independent holdout-v12 run `37218652869`でMistral / Google / Groq 26/26、authority failure 0、wrong-target Relevant 0、false relevance rejection 0、utility miss 0。
- **#463 source attribution:** independent holdout-v2 run `37326666360`でMistral / Google / Groq 18/18、useful attribution 6/6、citation coverage 100%、provider failure 0、全hard gate 0。
- **#472 release closeout:** `reasoning-harness-core`を0.6.0へ進め`engine-v0.6.0`でreleaseする。release promotionではaccepted runtime semanticsを変更しない。公開済み`reason-v0.5.3`はEngine 0.5.0のまま保持し、その後別CLIの`reason-v0.5.4`がEngine 0.6.1を採用した。

## トラックD — Engine 0.6.0以降の保守（0.6.1公開済み）

Engine 0.6.0のmilestoneと`engine-v0.6.0` releaseは完了済みで、変更しません。そのtag以降にmainへmergeした変更は、**公開済みEngine 0.6.0のsource releaseには含まれません**。

- **#474 launch表現の限定的な修正:** 肯定形`has made … generally available`を順序・局所性がある場合にのみ認識し、否定形は引き続きfail closed。肯定形と複数の否定形を回帰テストで保護します。過去の0.6.0 acceptanceを遡及変更しません。
- **#475 / milestone #9 Engine 0.6.1 closeout:** `engine-v0.6.1`を独立source releaseしました。PR #480/#481/#482のexact-head CIはPASS、リリース候補は23/23。独立v2は30/30、Mistral/Google/Groqのliveは計36/36 PASS（run 37935245178）。以前の独立v1 FAILは変更せず保持します。
- **#476 wrong-target launch binding:** `has made … generally available`を対象自身に結び付け、他対象・節またぎ・否定の表現からadvisory model判断による誤昇格を防ぎます。
- **#479 launch根拠の事実性:** 最新v17/v30は対象自身の肯定的事実だけを正のrelationとして受け入れ、条件・否定・疑問・架空・未検証の主張ではfail closedにします。歴史的な評価版は変更しません。
- **#477 legacy MCP timeout:** 歴史的な評価に必要な凍結済みv1実装を変更せず、期限管理された後継v2/v3への移行を推奨します。v2のblocked-stdin回帰テストを追加し、旧v1の期限超過リスクは明示して管理します。この対応は0.6.1 **source release**の対象ですが、Reason CLIリリースは別です。
- **#465 CI fixture安定化:** legacy MCP subprocess transport testの断続的な失敗は、semantic correctnessやfreeze済みevaluationと分けて追跡します。
- **#467 / #470 依存関係保守:** 通常のCargo依存更新はEngineのsemantic acceptance記録とは別に管理します。
- **Engine 0.7ソース系列:** 0.7.0で出典照合の採用範囲を公開し、0.7.1でマージ済み#512/#514/#515修正をまとめます。配布CLIへの採用は別リリースです。

## トラックE — Harness Engine 0.7: 修正パッチと保留中の仮説

[Engine 0.7.0](engine-0.7.0-release.ja.md)は、#487 baseline・#496の承認ホスト制御・#492の固定した独立合成評価後、#490の任意のホスト承認付き出典照合・対象別表示を公開しました。元のConflict・claim・引用は維持し、モデルの助言はレビュー許可や外部truthを作りません。同じOSユーザーの自動keyring E2Eは、独立した人間の承認証明ではありません。

[Engine 0.7.1](engine-0.7.1-release.ja.md)は、マージ済み#512の日英準備記述・#514/#515の発売記述修正をまとめます。歴史的v16/v29、凍結観測、machine契約を維持します。パッチ固有の検証と限界は0.7.0のprovider観測と分けて記録しています。

**[Engine 0.7.2](https://github.com/git-ksk/reasoning-harness/releases/tag/engine-v0.7.2)をEngine単独の通常ソースパッチとして公開済みです。** [リリースPR #525](https://github.com/git-ksk/reasoning-harness/pull/525)の公開commitは`296690a86e049b75ee693ae5032a71504366137c`。#523で修正した[#520](https://github.com/git-ksk/reasoning-harness/issues/520)の架空・撤回・偽の上位文脈と、[#521](https://github.com/git-ksk/reasoning-harness/issues/521)の元の取り消し線・否定記号をv17/v30で保持します。最終候補はworkspace 1490成功・失敗0・ignore 8、strict Clippy・format・fixture20件・元archive13件を通過。最終PR head CI 23/23、マージ後CI 22/22も成功。受け入れ済みの新規独立v10 50/50、旧v16/v29の597入力byte一致を保持。[リリースノート](engine-0.7.2-release.ja.md)／[修正報告](launch-context-markers-520-521.md)／[0.7.2ロードマップ](engine-0.7.2-roadmap.ja.md)を参照。[#524](https://github.com/git-ksk/reasoning-harness/issues/524)と[Milestone #11](https://github.com/git-ksk/reasoning-harness/milestone/11)で公開完了を記録します。過去tag・初回失敗は不変。現在の公開CLIは0.5.5 / Engine 0.6.1で、合成・ローカル・CIの成功を新しいlive-providerの正しさ、外部truth、実ユーザーの有用性の実証とは扱いません。

[Milestone #18](https://github.com/git-ksk/reasoning-harness/milestone/18)／[親#486](https://github.com/git-ksk/reasoning-harness/issues/486)は、保留した[#488の出典系譜](https://github.com/git-ksk/reasoning-harness/issues/488)、[#489の信頼済み改訂関係](https://github.com/git-ksk/reasoning-harness/issues/489)、[#491の追加回答可否・再取得](https://github.com/git-ksk/reasoning-harness/issues/491)のためOPENです。広い新機構は保留です。10月22日の保存baseline/候補artifactで、#491の取得制御・表示に限る不備が実証され、PR552で対応しています。広いsufficiency/reacquisition機能の採用や改善の立証には、別の測定・受入固定が必要です。限定的なソースパッチの公開は妨げません。

修正した2件が0.7.2の修正範囲です。保留3件は実験が必要な改善案で、追加の既知不具合3件ではありません。ほかの不具合が皆無とするものでもありません。#465の旧MCP CI安定性と#506のCLI配布検証は別工程です。

公開済み製品はCLI 0.5.5 / Engine 0.6.1です。#506にはWinGetなどの別配布受入を残します。Engine 0.7のCLI採用は#531の評価後に判断します。

## 昇格ルール

新しいreasoning mechanismは、1回良いexperiment結果が出ただけではsupported product behaviorへ昇格しません。

必要に応じて:

1. authority boundaryを明示;
2. deterministic regression coverage;
3. calibration / development evidenceとindependent evaluationの分離;
4. frozenまたはprovenance-stableなevaluation identity;
5. operational stabilizationとsemantic scoringの分離;
6. runtime / contract identityと必要なrollback;
7. fail-closed behaviorを弱めないCLI/API integration。

historical FAIL / INCONCLUSIVEは、後続fix後に書き換えてPASS扱いしません。

## このロードマップでやらないこと

現在のgeneral-use productizationではReasonを以下へ変えません。

- write-capable coding agent;
- background autonomous agent platform;
- correctness core内の汎用browser / RAG crawler;
- task完了のためsilentにmodel/providerを切り替える仕組み;
- retrieval / tool / model textを便利だからtrusted扱いするproduct。

必要なら別のproduct / authority designとして扱います。

## 過去のリリース / 研究

v0.1.0〜v0.4.2のimplementation chronology、completed milestone、旧evaluation coordinate、research provenanceは[Product roadmap history](product-roadmap-history.ja.md)を参照してください。

現在release済みの内容とuser-facing gapは[Project status](project-status.ja.md)、全docsの入口は[Documentation index](README.ja.md)です。
