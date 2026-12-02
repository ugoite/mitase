# Mitase v0.3.0 実装・正式リリース計画

> This is the v0.3.0 release contract. For the current v0.3.1 Proof boundary,
> facet-report, and deterministic duplicate-diagnostic semantics, see [ADR
> 0007](./adr-0007-canonical-proof-boundaries.md), which amends the related
> rules below. The v0.3.0 release artifacts remain immutable historical records.

2026-11-29 ｜ 対象 `Ugoite/mitase` ｜ 設計確定案  
設計調査基準 `main@ad69b1ee0830a14d410a8b0d6717270d016790f2`、実装 cutover 基準 `origin/main@b33ceba432cfb3f14e7a8323ac51bc1142dc3d60`、公開基準 `v0.2.5@91da772`

## 1. 製品契約と歴史

Mitase は、リポジトリが記述した意図を実装と検証証拠に結び付ける仕様コンパイラである。独立した約束、規範の適用、責務境界、実物との関係を必要な箇所で一度だけ書く。型、逆辺、状態、識別子と表示は、一意に求まるものを派生させる。仕様が義務を生み、各義務に一次証明 owner が一件付く。リポジトリ内の関係の成立、テストが保証の反例を検出すること、実行の成否は別の事実である。

意味は authoring、実装・native identity はソースと manifest、形式契約は OpenAPI 等の実物、実行と結果は外部 CI が正本となる。Mitase は読む、解決する、評価する、報告する。Work、Agent、テスト実行、patch、delivery を製品に含めない。唯一の限定書込は `init` による不足した設定・spec-root marker の作成。上書きや推測による規範、実装、テスト、リンクの生成は禁止。実行用 command や runner arguments の転記は廃止する。

| 歴史上の決定 | v0.3.0 で継承するもの |
|---|---|
| Re-Foundation、ADR 0002 | 意図と exact artifact の結合、変更影響、Ugoite での実用検証、実行責任の分離。新 ADR が frozen graph の宣言形と Proof の扱いを明示的に改定する。 |
| 0.2.1 PR context、0.2.2 Facet Projection | base/head の影響説明と、著者が意味を付けた facet の投影。facet は任意の分類。 |
| ADR 0003・0004、0.2.3 | bounded init と「authoring が正本、Semantic IR は派生」。v0.2 の `migrate`、移行 crate、v0.2.2 表現を固定した digest fixture は今回で退役。 |
| 0.2.4・0.2.5 | parser と scope の資源制限。Meaning Before Structure と Q001–Q005 の区別。品質上の疑いは根拠を添えて提示する。 |
| `bab955341`、`ad69b1ee` | native test の batch resolution、JSON span の枝刈り、JS/TS parse と inventory scan の再利用。 |
| stable release train | 4 Unix target、exact SHA、candidate manifest、同一 bytes の昇格。旧 source/config/JSON/Rust API を受ける経路は廃止。公開済みタグと artifact は履歴として保持。 |

[Re-Foundation](https://github.com/ugoite/mitase/blob/ad69b1ee/docs/project/mitase-re-foundation-freeze.md) · [ADR 0002](https://github.com/ugoite/mitase/blob/ad69b1ee/docs/project/adr-0002-remove-work-execution.md) · [ADR 0003](https://github.com/ugoite/mitase/blob/ad69b1ee/docs/project/adr-0003-bounded-bootstrap-initialization.md) · [ADR 0004](https://github.com/ugoite/mitase/blob/ad69b1ee/docs/project/adr-0004-authoring-authority-semantic-ir.md) · [v0.2.5](https://github.com/ugoite/mitase/releases/tag/v0.2.5) · [#1101](https://github.com/ugoite/mitase/pull/1101) · [#1105](https://github.com/ugoite/mitase/pull/1105)

## 2. 現行実装の調査結果

| 確認箇所 | 設計への反映 |
|---|---|
| authoring と semantic model | long 形が semantic 型を直接使い、short 形が別の入力型から同じグラフを作る。入力専用の文法ひとつ、読み戻せない派生 IR ひとつにする。 |
| Workspace、Validation、readiness | current/catalog の各索引に加えて、`validate_targets`、`current_verification_covers`、`assess_verification_claim`、readiness が検証判定を実施している。共通解決・評価後の projection に置き換える。 |
| 変更検証と PR | baseline 再構成、Git diff、snapshot 取得が複数経路にある。旧 `work` 等の config を取り除く前処理と旧ブランド切替の特例も現存する。この処理を削除した後の旧形式 baseline を明示的に扱う。 |
| Inventory | Rust の cfg・モジュール探索と test identity はある。JS/TS の `test` / `it` 等の構文検出だけで framework 帰属、収録、skip、suite を判定できるとは限らない。発見した candidate をそのまま owner にしない。 |
| 公開面・契約 | 現行 public-entrypoints probe の起点は明示 `exposes`。Inventory の public symbol 全数を規範化しない。cross-facet の個数で契約を要求する `MITASE-CONTRACT-006` を退役し、宣言された実際の契約を検証する。 |
| VS Code・生成物 | Rust LSP に加え VS Code の `src/model.js` が YAML から独自 index を構築する。coverage summary と docs generator も YAML を直接読む。各 consumer を公式 projection へ切り替える。 |

[authoring](https://github.com/ugoite/mitase/blob/ad69b1ee/crates/mitase-authoring/src/lib.rs) · [workspace](https://github.com/ugoite/mitase/blob/ad69b1ee/crates/mitase-workspace/src/lib.rs) · [validation](https://github.com/ugoite/mitase/blob/ad69b1ee/crates/mitase-validation/src/lib.rs) · [readiness](https://github.com/ugoite/mitase/blob/ad69b1ee/crates/mitase-validation/src/readiness.rs) · [inventory](https://github.com/ugoite/mitase/blob/ad69b1ee/crates/mitase-inventory/src/lib.rs) · [CLI](https://github.com/ugoite/mitase/blob/ad69b1ee/src/lib.rs) · [VS Code model](https://github.com/ugoite/mitase/blob/ad69b1ee/editors/vscode/src/model.js) · [docs generator](https://github.com/ugoite/mitase/blob/ad69b1ee/scripts/generate-site-docs.py) · [coverage summary](https://github.com/ugoite/mitase/blob/ad69b1ee/scripts/ci/write-spec-coverage-summary.py)

指定 SHA の追跡済み自己仕様 YAML と root config は **12 ファイル、82,067 UTF-8 bytes、1,751 行、非空 1,730 行**。config は 1,661 bytes、public-entrypoints は 6 ファイル・21,100 bytes・576 行。YAML 構造上は Philosophy 3、Principle 4、Policy 7、Rule 8、Requirement 2、Criterion 18、Feature 20、Binding 66、Target 93、ownership scope 67、Contract 0。`satisfies` 19、`verifies` 28、`exposes` 37。18 Criterion すべてに検証リンクがあり、7 Criterion に複数本ある。実際の解決、適格性、実行成功、時間は M0 で測る。 [自己仕様](https://github.com/ugoite/mitase/tree/ad69b1ee/docs/mitase) · [自己設定](https://github.com/ugoite/mitase/blob/ad69b1ee/mitase.yaml)

## 3. Authoring・設定・exact ref

### 3.1 最小入力

`mitase/config/v2` が authoring v3 を選択する。文書単位の schema・namespace・category・kind は廃止。通常の strict repo は次の設定だけで開始できる。`init` が生成するのは schema 行と既定 `docs/mitase/.gitkeep`。dry-run、再実行、衝突や symlink による workspace 外書込の拒否を維持する。

```yaml
schema: mitase/config/v2
validation:
  preset: strict
```

```yaml
requirements:
  REQ-SAVE-001:
    statement: 同じ保存要求を再送しても履歴は増えない。
    implements: crates/store/src/save.rs#symbol=save_once
    verifies: crates/store/src/save.rs#test=tests::save_is_idempotent
```

この三つのフィールドから Requirement、default Criterion、Feature/Binding、default Proof、owner の辺を構成する。Rust と TS/JS の、manifest と適格な native test を持つ同等 fixture をそれぞれ strict で成功させる。

### 3.2 一つの型付き文法

- root は `philosophies`、`policies`、`requirements`、`features` のうち一つ以上。値は ID-keyed mapping。ID は全 spec root で一意。既存の種別別 ID と lower-kebab の local ID 規則を採用。独立した文脈は任意の `description` に置く。空の定義、未知 field、重複キー・ID、YAML alias・merge key を拒否し、値と辺の source span を保持する。
- 単一規範は親直下の `statement` と同じ規範フィールドで書く。複数の独立規範は Philosophy の `principles`、Policy の `rules`、Requirement の `criteria` に二件以上の mapping で書く。両形は排他的で、同じ parser と semantic 型に降ろす。単一の local ID は `default`（例 `REQ-SAVE-001#criterion.default`）。分割時に明示 `default` を一件残せば既存 anchor を維持できる。
- Rule の `governed_by` は Principle、Criterion の `governed_by` は Rule への辺。Requirement 親の指定は全 Criterion に適用され、子は追加できる。重複した有効辺を診断する。Rule の強さは `level`（既定 `must`、任意 `should` / `may`）。`documents`、Rule の `enforced_by`、`evidenced_by` は説明・強制箇所・資料への exact ref。これらの辺から実装 owner や Proof owner は作らない。
- `implements` と `verifies` はそれぞれ ref 一件または非空列。`verifies` の列は複数 owner 候補を宣言でき、解決・native eligibility の判定後、同じ canonical test identity を一件に畳んで Proof ごとに一件であることを評価する。複数の distinct eligible identity は `MITASE-PROOF-003`。未解決・不適格な追加候補はその固有の診断を出す。重複キー、default と explicit proofs の併用は構造エラー。正常な評価結果には owner は一件だけが残る。同じ正規 identity を繰り返す実装辺・所有宣言等も正規化後に診断する。
- artifact ref は workspace-relative path、または path と `#symbol=…`、`#test=…`、`#heading=…`、`#operation=GET%20/path`、`#pointer=…`、`#marker=…`。path だけは file identity。JSON Pointer は RFC 6901 に従い空値を root とする。他の selector は空値を拒否。operation は method と OpenAPI path の組。provider が曖昧な場合だけ fragment 末尾に `&provider=<id>` を指定できる。file の provider 指定形は `path#file&provider=<id>`。
- 区切りの `#`、fragment 値内の `&`、リテラル `%` は percent-encode。分割後に一度だけ UTF-8 decode。引用スカラー内の空白は値になり得る。path は POSIX 形式。絶対パス、ドライブ接頭辞、backslash、空 segment、`.` / `..`、encoded separator、制御文字、workspace 外へ解決する symlink を拒否する。Git tree、staged index、worktree、LSP overlay で同じ規則を使う。
- 通常の `#test=` はそのファイルの native test 名。Rust は qualified module/test 名を解決し、同一ソースを複数 target が収録する場合だけ `&harness=`（manifest path と native target の組）で特定する。JS/TS は同名を区別する必要がある場合だけ `&suite=`（外側からの literal suite 名を `/` 区切り、名前中の slash は percent-encode）と `&project=`（native config の workspace 相対パス）を使える。同一ファイル・同一suite内でnative runnerが同じ名前を複数宣言に割り当てる場合だけ、one-based `&line=` でrunnerが報告した宣言開始行を指定できる。各重複宣言の開始行は一意でなければならず、同じ開始行の重複は曖昧として拒否する。一意な名前にlineを書くことは不要なqualifierとして拒否する。これらは当該native identityに照合し、無意味なqualifier、重複キー、未知キーを拒否する。
- spec ref は `spec:` 接頭辞を使う。例は `spec:POL-SAVE-001#rule.idempotency`、`spec:FEAT-SAVE-001#target.commit`。著者が宣言した ID と既定 anchor を参照できる。派生 Feature/Binding ID は projection の結合に使う。解決後に canonical identity へ正規化し、複数候補が残れば selector の修飾を求める。

### 3.3 Feature・契約・所有の意味

```yaml
features:
  FEAT-SAVE-001:
    targets:
      commit: crates/store/src/save.rs#symbol=save_once
      recover: frontend/src/save.ts#symbol=recoverSave

requirements:
  REQ-SAVE-001:
    criteria:
      once:
        statement: 保存要求を再送しても履歴は増えない。
        implements: spec:FEAT-SAVE-001#target.commit
        verifies: crates/store/src/save.rs#test=tests::save_is_idempotent
      recover:
        statement: 通信断後に利用者が保存を再開できる。
        implements: spec:FEAT-SAVE-001#target.recover
        verifies: e2e/save.test.ts#test=recovers after a lost response
```

- 明示 Feature は独立した責務境界が必要なときだけ記述する。`responsibility` は境界が既存の関係から読めない場合の任意の説明。`targets` は alias → exact ref。`owns` は exact file または provider が一意に解決した named module の非空列。module scope は ref の `#module=…` を ownership の位置だけで使用。glob・無条件 path prefix を受け付けない。展開上限を ownership の規則に置き、現行の既定 64 units を初期値とする。上限超過は全展開が確定していない状態として扱い、途中結果で ownership を成立させない。任意の `facets` は分類名 → target alias 集合。未分類は report で分かる。
- 明示 Feature の target または scope に含まれる artifact への direct link は同じ Feature に結合。明示 owner がなければ direct implementation artifact 一件につき Feature/Binding を派生する。同じ artifact を複数 Criterion が実装辺に持てる。別 Feature が同じ identity を所有する exact/scope の競合はエラー。private helper は provider が証明できる lexical containment で扱う。re-export は一意な実体への言語上の関係を使う。隣接、import、dependency、来歴のみから所有を広げない。
- `contracts` は Feature 配下の local ID mapping。各契約に形式契約の exact `source` と、参加者の役割名 → exact ref の `participants`（異なる identity 二件以上）。Criterion の `contract` が保証を一方向に結ぶ。契約から保証への一覧は派生。current の source・参加者・保証の閉包を検査し、境界に接続する実装関係を確認する。形式契約への適合は対応する native test が担う。facet 数や participant 数は Proof の数を増やす根拠にならない。
- `generated_from` は output の target alias → source refs。関係を解決し、循環を拒む。公開面に独立した接続があるとき `exposes` は公開 exact ref → target alias。明示関係を owner と current Criterion まで追う。単なる public exposure は Inventory に残し、契約の未宣言を一律エラーにしない。公開されたライブラリ・CLI の独立した約束は自己仕様移行時に識別して残す。
- `status: planned` は Requirement / Criterion / Feature の意図。既定は current。planned 親から current 子は作れない。planned は catalog に残る。将来の実物のリンクは存在するまで省略する。記述済みのリンクは planned でも構文と exact 解決を検査する。retired の経緯は Git と歴史資料に置く。
- Snapshot ごとに一つの有効 inventory profile を使う。独立した適用境界がある Criterion だけ、`when` で設定済み profile ID を非空列として指定できる。条件外は catalog に残す。Rust の production exposure と test reachability はそれぞれの cfg で判定する。manifest、framework 設定、profile で分かる根を取り込み、不足情報だけ config で補う。
- 空 repo、support/metadata のみ、実装がまだない planned-only repo は有効。対象内に active production code があり適用 current Criterion がゼロなら `MITASE-SCOPE-001`。発見が partial で空と確定できない場合はその理由を報告する。対象外を明記する必要があれば範囲と理由を記録し projection に出す。除外済み、repo 外、inactive の artifact を明示 ref で current に戻せない。全 first-party product scope の無言の消去を拒否する。

## 4. Proof Ownership と評価契約

### 4.1 義務の生成

評価対象は有効 profile に適用される全 current Criterion。動作 Criterion には一つ以上の有効な実装辺と、一件以上の Proof を要求する。実装辺・テスト参照が空でも義務は生成される。複数 artifact、言語、facet、テストケースを数えて義務を増やさない。

- 通常は暗黙に `proof.default` が一件発生する。owner 候補は Criterion の `verifies`。各 ref を exact に解決し、適格性を評価して canonical test identity ごとに重複除去した後、有効 owner 一件を要求する。Proof の対象は Criterion の独立した保証であり、artifact ごとの実行状況は別のデータである。旧 `covers` が表した可能性のある独立観測は移行時に復元する。
- 保証が別々に成立・反証されるなら Criterion を分ける。同じ Criterion に別観測が必要な場合だけ `proofs` に二件以上を記述し、default を置き換える。各 Proof の境界が Criterion と既存 Contract / Feature の関係から一意に読めるなら、scope や observation を再記述しない。区別を復元できない場合に限り、既存 target / contract participant への `scope` または短い独立 `observation` を記す。scope は Criterion の実装辺または結合先の契約に属すること。同じ scope を別名で複製した場合や、独立性を根拠で示せない分割を診断する。owner の省略は解析でき、欠落として報告する。
- 同じ exact test が複数 Proof に現れることは有効。各反例がそのテストで検出できることはレビューと外部 CI が確かめる。名前や artifact の共有だけで二義務を統合しない。
- 独立した構造的不在の保証は `absent: <exact artifact ref>`。この Criterion では `implements`、`verifies`、`proofs`、`contract` は排他。内部の構造検査が一件の証明を担当する。対象が残っていれば違反。未対応 selector・除外・読取不可・構文エラーは判定不能。inactive だけではソースからの不在は成立しない。

```yaml
requirements:
  REQ-PORTABLE-001:
    statement: 保存された内容を別の実行環境から同じ意味で再開できる。
    implements: crates/store/src/save.rs#symbol=reopen
    proofs:
      local-reopen:
        observation: 別のローカルプロセスが永続化済みの内容を再開する。
        verifies: crates/store/tests/portable.rs#test=local_reopen
      packaged-reopen:
        observation: 配布物の CLI が同じ内容を再開する。
        verifies: e2e/portable.test.ts#test=reopens through the packaged CLI
```

### 4.2 Owner の適格性

`verifies` の対象は、当該 profile で一意に解決し、実体と有効な harness への所属を静的に確定できる native test。Rust は crate/target/module/test の文脈、JS/TS は project/framework/suite/test の判別可能な文脈を identity に含める。provider をまたいで同一 native identity が見つかる場合は一つの実物に正規化する。解決できない、曖昧、除外、非テストは無効。known inactive、`#[ignore]`、ts/js の skip/todo、default で観測対象外となる focus selection は一次 owner として無効。依存する cfg や収録が不明なら `unknown`。所有判定は実行可能性の静的根拠を扱う。

初期受入は通常の Cargo unit/integration と、manifest・静的設定から帰属を決められる Node `node:test`、Vitest、Playwright、Deno の literal test/suite。プロジェクト固有 wrapper、動的タイトル・suite、任意 JS で生成される runner 設定は partial として根拠を返す。パラメータ化されたテストは provider が宣言の native identity を一意に証明できる場合に宣言単位で扱う。生成ケースの列挙は不要。未対応形式は既存 framework の適格な薄い native test から検査関数を呼ぶことで結び付けられる。

静的な JS/TS の対応範囲は次のとおり。framework import はlocal aliasを含めて字句参照を確認し、同名のshadow、再代入、曖昧なimportがあれば、そのbindingを含むfileから owner を作らない。frameworkをimportしただけではtestと認めず、projectのscriptとdefault test patternを照合する。任意の設定fileやwrapperの意味は実行せず、対応範囲外はownerとして採用しない。

| Provider | 静的な所属根拠 | 認識する宣言と制限 |
|---|---|---|
| Node | 直近の `package.json` の `scripts.test` が `node ... --test <workspace-relative exact path>` を直接指定 | `node:test` からimportした `test` / `it`。Node optionの後ろにある正確なfile pathを要求。 |
| Vitest | packageに `vitest` dependency、直接の `vitest run` script、標準の `.test.*` / `.spec.*` 名。`vite.config.*` / `vitest.config.*` / `vitest.workspace.*` があるprojectは現状unknown | `vitest` の `test` / `it` と literal suite `describe` / `suite`。 |
| Playwright | packageに `playwright` dependency、直接の `playwright test` script、標準の `tests/` 配下と `.test.*` / `.spec.*` 名。Playwright configがあるprojectは現状unknown | `@playwright/test` / `playwright/test` の `test` / `describe`。 |
| Deno | 直近の `deno.json` の `tasks.test` が直接 `deno test` を呼び、exact pathか `_test.*` conventionに一致 | `Deno.test` のliteral title。 |

skip/todo宣言と、それらを含むsuite配下はownerにならない。`.only` があるfileではfocused testとfocused suite配下だけを候補にする。動的なrunner設定、suite名、またはtest名を静的に一意化できないときはfail closedにし、適格な薄いnative testから対象checkerを呼ぶ形にする。

コマンド文字列、任意の script の存在、文書、通常関数、CI ジョブ名を動作 Proof に昇格させない。独立した checker が必要なら native test の入口から呼ぶ。その実行は外部 CI 側。Mitase 内蔵の exact structural check の結果は別種の証拠として出す。関係が成立した状態は `owned` と表示する。テストを実際に実行したこと、assertion の妥当性、コードの行 coverage は静的評価の出力に含めない。

### 4.3 事実・診断・終了値

一回の評価で、各 Criterion の applicability、各実装辺の resolution、各 Proof の意味・owner・`owned / missing / invalid / unknown`、構造証拠の結果、根拠・provenance を確定する。planned・条件外は catalog。すでに exact ref 診断で説明した invalid / unknown を `missing` として二重発行しない。一件の異常に関連 location を付ける。Inventory 全体が壊れている場合は評価を `partial` とし、同じ原因で全義務に連鎖エラーを出さない。

| 検査 | standard | strict |
|---|---|---|
| 不正 schema、重複 key/ID、曖昧・不正 ref、重複辺、ownership 競合、宣言された不在の違反 | error | error |
| `MITASE-PROOF-001` current の実装辺不足、`002` owner 未宣言 | warning | error |
| `MITASE-PROOF-003` 一義務に複数の distinct eligible owner | warning | error |
| `MITASE-PROOF-004` owner の明示的不適格、`005` 必要な証拠が未知・未対応 | error / warning | error |
| `MITASE-SCOPE-001` 対象コードがあるのに適用義務ゼロ、`002` 対象判定の partial | warning | error |
| Q001 規範の反復、Q004 重複候補 | warning | warning |
| Q002 一度限りの Policy 候補、Q003 cohesion の疑い、Q005 説明の反復 | 現行の warning / info | 同左 |

Q001/Q004 は再現可能な手続きで出る。現行 Q004 の「正規化した同文・共通 Rule・共通実装 identity 一件」は、異なる適用範囲や観測があるため同一義務の証明には足りない。advisory として保持し、同じ正規化辺や同じ explicit scope の二重記述だけを構造エラーとする。Q003 は implicit Feature 数で Requirement を分割しない。独立 scope や関係による従来の意味を確認する。Q005 は説明フィールドが残る場所だけで評価する。

`validation.rules` は既知 rule ID への `error / warning / info`。固定エラーの降格と advisory の error への昇格を禁止。未知 ID、無効値を設定診断にする。今回発火しなかった rule の override は `config effective` で由来を追えるようにし、違反を修正した途端に設定違反となる規則は置かない。parser・scope 資源制限の明示 override は severity と分ける。repo-wide validation は全 current 義務を評価する。readiness probe での選別と段階 ladder は retire し、評価の軸別進捗を report の集計で提供する。

検証コマンドは合格 0、評価済み違反または不正入力 1、I/O・Git 読取・内部処理失敗 2。inspection は report を生成できれば 0、評価状態を payload に載せる。severity を違いとして持つ診断は事実の評価後に一箇所で決める。 [Q001–Q005 の実装](https://github.com/ugoite/mitase/blob/ad69b1ee/crates/mitase-validation/src/quality.rs) · [archived v0.2.5 plan](https://github.com/ugoite/mitase/blob/ad69b1ee/docs/project/mitase-v0.2.5-spec-quality-plan.md)

## 5. 一つの評価経路と public surfaces

```text
source files + effective config + immutable repository view
  → typed authoring and provenance
  → derived semantic IR
  → inventory + exact resolution + normalized relations and ownership
  → evaluated snapshot (ProofAssessment + structural facts)
  → diagnostics and read-only projections
```

| 責務 | 実装単位 |
|---|---|
| authoring / spec-model | parser と default 展開を統合。semantic node/edge/anchor と解決前 ref の型を保持。IR に入力用 deserialization を付けない。旧 claim/runner/covers 互換型を削除。 |
| project-model | config v2、有効な provider/profile/excludes と出所を解決。runner preset を撤去。rule registry は validation 境界から参照し、診断 crate は型・表示・安定順を提供する。 |
| inventory / code-intel / workspace | semantic identity への resolver は一つ。Git snapshot・比較元・current worktree・staged index・overlay の入力境界を共通にする。Cargo roots/cfg、scope、batch parsing、exact spans を再利用し、raw path は入力、canonical identity は結合キー。関係を一度正規化し、forward/reverse・catalog/current index を派生。 |
| validation | 既存判定を一つの immutable evaluation に置換。構造・quality・ownership・Proof を別責務として同じ resolved graph 上で評価する。severity は最後。consumer から resolver/assessor を個別呼出ししない。 |
| CLI / LSP / VS Code / docs / coverage | 評価と索引を投影。CLI と LSP は snapshot/profile が同じ場合、同じ診断 ID・根拠・span。一時 overlays は open document の内容を含め、構成や source 変化で再評価する。VS Code は CLI projection を読み、独自 YAML 解釈と推測による trace resolution を削除する。 |

CLI は `mitase/cli/v2` の一つの JSON envelope（`schema_version`、`operation`、`status`、`data`、`diagnostics`）を使用する。`report graph . --format json` を一つの公式交換用 projection にする。snapshot ID、profile、inventory completeness、項目・辺・正規 identity・provenance・proofs を持ち、proof は key、criterion、適用範囲・種類・owner とその判定・根拠を含む。実装辺と owner 位置の path/span を既存 LCOV parser が結合できる粒度で出す。ソートは型と安定 key。package・framework 等は解決できた native metadata の投影として出し、実行コマンドは出さない。人工 ID は解決された構造上の key から決定し、内容 hash や行番号で ID を作らない。JSON の path は POSIX ルート相対、span は UTF-8 byte offset の 0 始まり・終端排他。LSP の位置変換はこの span と当該 document view を用いる。`status` は assessment の完全性を表す `complete / partial / unavailable` で、検証の合否とは独立。検証の合否は severity と exit code で表す。

`check` / `validate workspace` は同じ workspace validation を共有する。`validate change` は §6。`normalize` は有効 config で解釈した派生 IR と provenance の read-only projection。`show` / `list` / `query` / `report facets` / `report pr` は各用途のビューとして保持する。独立した `report proofs` と readiness の別集計は作らない。生成 docs は graph を構造化入力とし、表示用の引用ソースだけ raw bytes から取得可。coverage script は path/span と LCOV の結合と出力のみ。既存 scripts・VS Code・release acceptance を同時に v2 envelope へ切り替える。旧 machine adapter は削除。

## 6. 変更検証と breaking cutover

Git provenance、snapshot の作成、path/range diff、base/head の評価は共通サービスを利用する。base と head を各一度だけ解決・評価し、同じ Git tree から config、manifest、inventory、参照先を読む。staged/working-tree/untracked の取込モードを混同しない。rename/delete は old path と old span、追加・可視性変更は new 側の exact unit で扱う。LSP overlay は別 snapshot。baseline の欠損や権限エラーを、空の評価や current 側の推測で置き換えない。

| 操作 | 契約 |
|---|---|
| `check` | head の全 workspace 評価。比較元を要求しない。切替 PR でも同じ新 binary と strict self-spec で検証する。 |
| `validate change` | workspace 評価に加え、対象内の変更 semantic unit の所有、current の実装・検証への影響、rename/delete と不在義務を検査する。旧形式を base に選ぶと `MITASE-BASELINE-001` で終了 1。読めない Git object 等は終了 2。 |
| `report pr` | 双方が新形式なら変更と semantic impact を表示。識別できた旧 config の base は `semantic_base: unavailable` と理由を表示し、Git の変更範囲と head の事実を出す。base からの義務の追加・削除・所有者の移動は判定しない。新形式の構文不正や取得失敗は既知の旧形式と区別する。 |

snapshot 間で exact 変更・所有・依存の事実を比較する。同一 canonical graph の整形や移動だけで更新を要求しない。実装・owner の切断、所有を失った active production unit は診断する。セマンティック provider の対象コードに file fallback を使って hunk の穴を埋めない。対象内のテスト変更は Proof owner の逆辺や明示した検証側 scope を使う。一般の回帰テストを製品 Proof にでっち上げない。support、対象外、未対応の区別を報告する。規範文の変更だけで実装や全 participant の byte 変更を機械的に要求する規則は、変更内容と影響先の報告・レビューに置き換える。実装や検証が変わるべきかは差分をレビューして判断する。

切替 PR では v0.2.5 または指定 SHA の旧 binary を調査用の別 checkout で実行して旧側のグラフを採取し、新 binary の head 評価と意味台帳で照合する。切替コミットを最初の v0.3 baseline とし、それ以降は通常の base/head 検証へ戻る。移行跨ぎを理由に production gate を成功扱いする例外は置かない。一般利用者には、公開版と新 authoring を同じ変更で切り替える手順、旧 pin に戻す場合は旧 authoring も同じ変更で戻す手順を案内する。製品から migration crate、旧 brand cutover helper、legacy config scrubber、旧 parser/JSON adapter を削除する。旧形式を識別する schema discriminator だけがエラー案内に必要。

## 7. 自己仕様の移行とテスト

### 7.1 意味で移す

M0 では既存 18 Criterion と規範・公開境界ごとに、意味、対象実体、旧 `covers` の観測、owner 候補、改定根拠を記録する。各旧項目は「継承」「複数へ分割」「同じ意味へ統合」「採用 ADR によって退役」のどれかで説明する。新 source と一時 ledger は別物。ledger を第二の利用者向け仕様や runtime 入力にしない。

| 既存の箇所 | 移行判断と一次証明 |
|---|---|
| PHIL-003 / 005 / 006、`policies/delivery.yaml` | 繰り返し検証できる規範、authoring の権限と非実行、exact evidence の条件を置く。最小仕様・派生・証明の比例性は独立した規範として定義し、Policy/Criterion への同文再掲を整理。 |
| `spec-model`、`project-config` | typed input の拒否、schema-less IR、effective config、同一 graph と severity 差は異なる故障。単一 integration fixture を使えても、独立した assertion は保持。readiness/runner の設定保存そのものは退役。 |
| `inventory-discovery`、`exact-identity`、`language-aware-inventory`、`stable-identity`、`semantic-diff` | exact native 解決、公開・support・cfg、selector ambiguity、構造的同一性と可視性変更を維持。Rust/TS/structured selector の違いを同じ名称のテストとして一律削除しない。 |
| `ownership-resolution`、`change-validation`、`contract-closure` | scope/identity conflict、planned、rename/delete、source・participant・保証の閉包。現行自己仕様に Contract instance がないため、実際に閉包を壊して失敗する fixture を設ける。 |
| `readiness-ladder`、`facet-projection` | ladder は有効実装辺・proof 状態・明示公開面の projection に統合。opaque facet の投影と JSON 接続の独立故障は残す。runner 不備という旧入力条件は native owner 不適格へ置換。 |
| `lsp-navigation`、CLI、VS Code | hover/navigation、診断更新、JSON envelope はそれぞれ独立した境界。core の判定 matrix を繰り返さず、同一評価の値が各端末に届くことを検査する。 |
| `workspace-bootstrap`、`docs-generation` | init の許可書込と、その後に空 workspace が通る性質を区別。生成 docs の freshness は公式 graph の実際の変化に追随することを検査。二重の同一 owner 宣言は一件にし、同じテストで複数の独立保証を担当する構成は許容。 |

`features/public-entrypoints/**` の発見済み一覧を削り、独立した公開契約・責務だけを正本に残す。各 current Criterion に実装と適格 owner、または構造証拠を用意する。runner・roots の既定値転記、旧 `covers`、重複した状態・分類・責務文を削除する。必要な変更と検証の移管は同じ PR に含める。

### 7.2 受入試験

- **文法・解決。** Rust と TS/JS 最小入力、legacy config/source 拒否、未知キー・重複キー、selector escaping、曖昧 native identity、provider 重複、workspace 外 path、空 repo、対象内コードだけの repo、planned-only、非標準 root と provider partial。
- **関係と Proof。** 実装一件を複数 Criterion が共有、実装複数でも default Proof 一件、同一 owner が複数独立 Proof を担当、未宣言 owner、複数 owner 入力拒否、alias の同一辺、scope 競合、独立観測と同一 scope の違い、planned/conditional/inactive/ignore/skip、構造的不在を誤認しないこと。
- **診断・変更・surface。** standard/strict の評価一致と severity 差、固定エラー降格拒否、LSP overlay と CLI の対応、JSON/VS Code/生成物の実使用、same-schema base と staged rename/delete、legacy base、Git object 欠落、明示契約の参加者削除または参照変更、end-to-end projection。
- **一次証明移管。** 重複を削る場合は保証を破った負の対照で採用先が失敗することを確認する。独立故障を一つずつ注入する。native test への再配置はテスト側で行い、Mitase に実行器を加えない。判定 matrix は最小の忠実な境界に、surface tests は接続固有の故障に置く。owner を持たない exact native test の目録は観測として提供し、すべてを Proof へ結ぶ台帳は作らない。
- **既存の repo gates。** `mise run check:repo`、`mise run test`、`mise run ci`。root Mise を正本とし、workflow は各 CI lane の配置・集約だけを担当。dependency cache と sccache の責務分離、PR/merge group の共有書込制限を維持する。`tests/v1_cli.rs` は `tests/cli.rs` に改名済みで、旧 digest regression と未使用 fixture を退役させた。

## 8. 統合順序

AGENTS.md に従い、umbrella Issue と各作業の Issue、独立 worktree、focused PR、review ledger と exact head の独立レビュー、required CI、merge を用いる。各 merge 時点の `main` を self-host 可能に保つ。次の M0–M6 は成果物の依存順であり、phase と PR の数を同じにはしない。 [AGENTS.md](https://github.com/ugoite/mitase/blob/ad69b1ee/AGENTS.md)

| Phase | 実施と完了条件 |
|---|---|
| M0 基準と棚卸し | 実装着手時の main SHA と公開版を再確認。全 field/consumer/18 Criterion/28 検証リンク、native inventory、診断、self-check time、Q findings、CI と公開 archive のベースラインを取得。集計コマンドと条件を保存。 |
| M1 設計を確定 | ADR と acceptance fixtures で §3–6 の一文法、ref/ID/span、profile、proof、scope、変更比較、診断、machine contract を固定。全旧 field は keep/derive/remove の一時台帳で決着。例の構文と provider の限界を言語別に確認。 |
| M2 共通基盤 | graph・native resolver・snapshot/Git diff 重複を、既存 entrypoint の共通実装にする変更から merge。既存 guard と性能を保てる準備だけ先行。公開済みの経路の横に別の validator や製品文法を常設しない。 |
| M3 breaking cutover | 新 parser/config、派生グラフと単一評価、旧型・重複した readiness 判定・移行専用経路を切替ブランチ上で統合する。M4 の最低限の consumer と自己仕様まで揃った単位で一回だけ merge。 |
| M4 自己仕様と全 consumer | strict self-spec、CLI/LSP/VS Code、生成 docs/LCOV、acceptance fixtures の最小整合分は M3 と同じ切替 PR。実装後の文書・テストの仕上げは独立してもよい。root/architecture gate、help、README、glossary、onboarding、診断、machine contract を揃える。 |
| M5 実物・性能受入 | 下記の Ugoite 代表範囲、同値保証の比較、partial/条件付き・legacy baseline の負の対照を確認。CI の要求と通常時の latency/peak memory/scan 回数を検証。 |
| M6 正式版 | version・release tooling を focused delivery として終え、required CI が通った exact merged SHA から候補を作成。四つの配布物を検証後、同じ候補を昇格。 |

移行用スクリプトが必要なら一時作業に置き、成果物の判定に使うのは旧版で採取した事実と新 compiler の公式 projection。移行後、恒久的な変換器・旧 spec parser・旧テスト gate を maintainer の日常経路に残さない。

## 9. Ugoite と性能の受入

`ugoite-current-ops-v3` は Ugoite の 2026-09-11 固定断面から config path の exact identity を検査する小さな authoring v3 コーパス。Ugoite の実測出典を維持し、v0.3 の acceptance と配布 smoke に使用する。これだけで製品全体の採用可否は判断しない。調査した Ugoite `main@478eb991be5c191aa343829943896a292a14f835` には authoring v2 YAML が 117 件あり、536 件の明示 Criterion、長い provider roots、Vitest・Playwright・Deno の設定と OpenAPI がある。 [Mitase の v3 固定コーパス](https://github.com/ugoite/mitase/tree/main/fixtures/acceptance/ugoite-current-ops-v3) · [Ugoite の設定](https://github.com/ugoite/ugoite/blob/478eb991be5c191aa343829943896a292a14f835/mitase.yaml)

- 正式候補の前に Ugoite の exact revision から Rust API、OpenAPI、frontend/Vitest、外部境界/Playwright、Deno tooling の必要な断面を採取して隔離 workspace で検証する。既存の約束・参照・証明をレビューで突合。複数 artifact、独立観測、同一 owner に複数義務、欠落/重複、不適格/unknown を含める。静的に未対応の framework 形式はどの義務に影響したかを記録し、v0.3 の適用範囲を明示する。production CI と pin は公開後の Ugoite 側 PR で切り替える。
- baseline/candidate は同じ runner、source と同等の検査義務で比較する。旧構文と新構文の authoring だけを対応させ、cold/warm を分ける。`check`、PR report、CI lane の p50/p95、peak RSS、inventory scan/native parse/baseline load 回数。目安各 10 回から始め、ばらつきが判定を妨げる場合は再測定。判定経路の staging とテストを取り違えない。明確な悪化はプロファイルで原因を解消してから候補化する。測定自体を通常必須 CI へ追加しない。
- repo 内の authoring と設定の **bytes と非空行の両方**が §2 の基準より純減。機械項目、公開 symbol catalog、runner/root 転記、重複 owner 等の実減を示す。意味や検査能力の切り捨て、別ファイルや全テストの注釈への移し替えは削減に数えない。生成物は別集計。必要な規範を残した上で未達なら設計を見直す。

**M5 実測記録（2026-11-30）。** Ugoite `478eb991be5c191aa343829943896a292a14f835` の同一ソース snapshot に一件の strict `REQ-OPS-006` 実装・owner 関係を置き、baseline `b33ceba432cfb3f14e7a8323ac51bc1142dc3d60` と v0.3 candidate `6d94a129e856003a83abe7abe34783f78c5e2344` を比較した。Rust-only native inventory を使用し、Ugoiteの実在する `canonical_global_config_path` 実装と `test_cli_req_ops_006_config_path_precedence_and_home_fallback` を参照した。Linux x86_64 debug binary、同じ環境で warm 10回を交互実行。p50は中央値、p95は10サンプルのnearest-rank。テスト自体は実行していない。

| Workload / 指標 | baseline | v0.3 candidate |
|---|---:|---:|
| Ugoite `check` wall p50 / p95 | 8.737 / 9.046 s | 8.880 / 8.989 s |
| Ugoite `check` peak RSS p50 / max | 79,834 / 80,032 KiB | 83,382 / 83,692 KiB |
| Ugoite `report pr` wall p50 / p95 | 17.686 / 18.162 s | 18.189 / 18.579 s |
| Ugoite `report pr` peak RSS p50 / max | 105,596 / 105,884 KiB | 110,530 / 110,816 KiB |
| self-spec `check:repo` wall p50 / p95 | 1.995 / 2.056 s | 2.133 / 2.259 s |
| self-spec `check:repo` peak RSS p50 / max | 36,380 / 36,556 KiB | 38,908 / 39,112 KiB |

`report pr` は両側に同じ参照実装ファイルのコメントだけを変える差分を与え、両版とも status complete / 診断0で終了。self-spec `check:repo` は各revisionの自身のstrict specを使う運用比較で、graphやauthoring義務が同一の比較ではない。`strace -f -c` を各workload一度実行した `openat` / `getdents64` 数は、Ugoite check が 743 / 18 対 771 / 18、PR report が 10,608 / 1,032 対 10,665 / 1,032、self-spec check が 1,103 / 1,343 対 986 / 957。追加の directory walk は見られない。peak map sampling のUgoite checkでは、約2,104 KiBが追加のprivate clean pages、約1,668 KiBがprivate anonymous pages。Rust-only条件なのでTypeScript providerによる増分ではない。

p50 wall latencyの増分は0.14–0.50秒。p95はUgoite checkが0.057秒改善し、PR reportは0.417秒増、self-spec checkは0.203秒増。peak RSSは2.5–4.8 MiB（4.4–7.0%）増加した。計測と独立reviewではsnapshotごとにinventoryを一度、canonical proof assessmentを一度だけ評価し、重複consumer evaluatorは見つからなかった。正確なnative identityとProof Ownershipに伴うこの増分をv0.3の範囲で受け入れる。cold filesystem-cache実測とper-source parse回数はv0.3.0比較では採取していない。Issue #1126では複数runnerの合成fixtureで追加受入・warm性能計測を行ったが、kernel page-cacheを落とすcold計測は環境制限で実施できず、source-parse回数も公開projectionから取得できない。詳細は[release acceptanceのv0.3.1測定](./release-acceptance.md#v031-ugoite-shaped-multi-runner-profile)を参照。release acceptance gateのcutover-debt auditは合格している。

同じ snapshot に対し TypeScript provider を含む自動discoveryも実行し、strict は成功した。Rust+TypeScript の確認は parser が処理できない `export type *` を含み、grammar 更新後に成功することを確認した。これはRust-onlyの前表と比較対象が異なるため、その時間は性能比較に混ぜない。

## 10. Definition of Done・正式公開

### 正式候補を作る前の負債削除監査（必須）

`scripts/ci/check-v3-cutover-debt.py` を `check-release-acceptance.sh` から必ず実行する。移行 crate・旧 authoring guide・旧 CLI test path・旧 fixtures の削除に加え、production parser / validator に短縮用の二文法、旧 schema、旧 runner metadata、旧 covers 判定、旧 Proof ownership 判定が残っていないこと、VS Code・docs generation・coverage が YAML を独自解析しないことを確認する。旧版 release notes、ADR、Re-Foundation の v0.2 の記録と、旧 schema を明示拒否する negative fixture は履歴・現行の rejection 契約として残し、互換経路とは数えない。検出した残存物は「履歴として意図的」「独立した現行意味」「削除すべき負債」のいずれかに分類する。最後のものは候補作成前に除く。検査のためだけに旧 parser、第二の台帳、汎用 migration utility を追加しない。

1. Rust・TS/JS 最小 fixture、自己仕様の全 current 義務、Ugoite の代表範囲が strict で成功。実物に対する旧保証の移行レビュー、必要な負の対照、native CI の全成功を記録。strict/standard で同一評価・同じ入力。旧互換経路と評価の二重実装は active path にゼロ。
2. `Cargo.toml` の workspace version を 0.3.0 に変更。installer の既定 release line、release notes、docs site、manifest/package/workflow の fixtures を更新。 `check-release-acceptance.sh` は 0.3 の配布境界・製品境界に絞る。`installed-binary-smoke.sh` と candidate workflow の fixture 選択を統一し、実配布 binary の version、strict fixture、旧形式拒否の代表例を検査する。
3. exact merged SHA で `release-candidate` を dispatch。Linux x86_64/aarch64、macOS x86_64/aarch64 の 4 archive を作り、各 native runner でその配布 bytes を smoke。candidate manifest、ID、SHA、公開予定 `SHA256SUMS`、`release-manifest.json`、installer と checksum の対応を確認。既存 manifest schema は意味が変わらないので維持。
4. 成功した candidate の run ID と candidate ID で `release-publish`。同じ bundle を GitHub Release と GHCR に公開し、`v0.3.0` が指す commit、全 archive、checksum、package blob を照合。公開途中の失敗は一致する既存 asset を確認し、同じ検証済み bundle で不足分だけを復旧する。競合 bytes があれば公開を停止。再 build、既存 tag の付け替え、既存配布物の上書きは禁止。
5. Ugoite 側の切替は公開済み version と SHA-256 を使う。source/config、CI の pin、consumer に合わせた検証を同じ変更に含める。公開前の candidate は代表検証に使い、production に持ち込まない。

[Release acceptance](https://github.com/ugoite/mitase/blob/ad69b1ee/docs/project/release-acceptance.md) · [Candidate identity](https://github.com/ugoite/mitase/blob/ad69b1ee/docs/project/release-candidate-contract.md) · [Candidate workflow](https://github.com/ugoite/mitase/blob/ad69b1ee/.github/workflows/release-candidate.yml) · [Publish workflow](https://github.com/ugoite/mitase/blob/ad69b1ee/.github/workflows/release-publish.yml)

将来扱う範囲は、任意の framework・動的生成テストの完全な逆引き、assertion の意味解析、異なる自然言語表現の同義性の自動確定。今期は exact な関係と構造上の事実を堅くし、判定できない部分の理由を出す。

**実装・リリース記録。** 設計調査と切替前 baseline は本文記載の各 commit に固定する。authoring v3、Proof Ownership、self-spec、全公式 surface と旧 active path の削除は umbrella #1110 下の Issue #1123 を一つの破壊的 cutover として実装する。release acceptance gate は上記の負債削除監査を実行し、v0.3 の公開前に M5 の代表 Ugoite 断面・性能比較をレビュー記録へ加える。v0.3.0 の version bump、候補 archive の受入、同一 bytes の promotion は、cutover PR merge 後に main から作る別の release delivery unit で実施する。公開済み v0.2.5 と過去の migration 説明は履歴として保持し、現行製品には旧 parser・adapter・変換器を持ち込まない。
