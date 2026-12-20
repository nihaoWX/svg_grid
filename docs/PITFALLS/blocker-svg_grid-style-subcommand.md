# R69：`svg_grid style` 子命令 + 安装器同步默认风格

- 轮次：R69（用户 2026-12-20 需求；任务书 `/tmp/r69-dispatch.md`）
- 基线：`64792e2`（R68 之后；R68 修复 commit `a19ee2f`）
- 修复 commit：见账本 `R69.code_after`（本报告随 commit1 提交，commit2 删除）
- 证据：`docs/PITFALLS/round-data/R69/{test.py,meta.toml}`（62 checks，A/B/C/D/T 五族；缺二进制 rc=2）

## 1. 现象

1. **A**：`svg_grid style` 子命令不存在（`unknown subcommand "style"`，rc=2），无法列出/查看数据根中的已保存风格。
2. **B**：`scripts/install-from-source.sh` 只装二进制、fixtures、字体，不把仓库默认风格同步到数据根。
3. **C**：网络安装器 `install.sh` / `install.ps1` 只装预编译二进制，不同步两个默认风格；`--help` 仍称 "binary ONLY"。
4. **D**：契约文档与默认风格同步未落进 `ARCHITECTURE/cli.md`、`ARCHITECTURE/install.md`。

## 2. 复现步骤

```bash
cd <repo>
# A: 修前 rc=2 unknown subcommand "style"
tmp_home="$(mktemp -d)"
mkdir -p "$tmp_home/svg_grid/style/assembly" "$tmp_home/svg_grid/style/draw"
cp docs/plot-style-examples/style1/default-assembly.md "$tmp_home/svg_grid/style/assembly/default.md"
cp docs/plot-style-examples/style1/default-draw.md "$tmp_home/svg_grid/style/draw/default.md"
HOME="$tmp_home" svg_grid style --list-assembly-style
HOME="$tmp_home" svg_grid style --view-assembly-style default
# B: 修前不写 $HOME/svg_grid/style/，且 --help 无 --no-styles
HOME="$tmp_home" bash scripts/install-from-source.sh --no-build --no-fixtures --no-fonts --dry-run
# C: 修前 install.sh --dry-run 无 style 行、--help 称 binary ONLY
bash install.sh --dry-run
grep -n "binary ONLY" install.sh
grep -n "default-assembly.md" install.ps1
```

## 3. 命令契约（`ARCHITECTURE/cli.md` §style）

- **语法**：`svg_grid style` 后恰好一个动作 flag，`--flag value` 空格分隔（不支持 `--view-...=<name>`）：
  `--list-assembly-style` / `--list-draw-style` /
  `--view-assembly-style <name>` / `--view-draw-style <name>`。
  未知 flag、缺 value、同时给多个动作、无动作 ⇒ 用法错 rc=2 并在 stderr 提示 `--help`。
- **数据根（运行时解析）**：`src/cli/style.rs:449` `run` 只调 `svg_grid::home::data_root()`；
  风格目录为 `<home>/svg_grid/style/assembly`（assembly）与 `<home>/svg_grid/style/draw`（draw），
  其中 `<home>` = `HOME`，否则 `USERPROFILE`（`home.rs` 规则，Windows 同）。
  `HOME`/`USERPROFILE` 均未设或为相对路径 ⇒ 数据根无法定位：stderr 说明、rc=3、不 panic、不落相对 `./svg_grid`。
  现场读取：每次命令实时读目录，不写编译期路径。
- **文件筛选**：只认小写 `.md` 普通文件；`UPPER.MD`、目录（即便名叫 `sub.md`）、非普通文件均忽略。
  目录不存在或为空：`--list-*` stdout 空、rc=0；目录存在但不可读或不是目录：stderr 说明、rc=3。
- **frontmatter**（`src/cli/style.rs:123` `parse_md`）：
  - 文件第一行必须为 `---`（允许行尾 `\r`；UTF-8 BOM 或其它内容不合规）；
  - 之后找闭合 `---` 行；块内 `name:` 与 `description:` 两个字段，允许冒号后空白裁剪；
  - 字段缺失或裁剪后为空 ⇒ 不合规；无闭合 `---` ⇒ 不合规；
  - 正文是闭合 `---` 之后剩余内容；
  - 文件读失败、非法 UTF-8 ⇒ 不合规。
- **`--list-*`**（`src/cli/style.rs:332` `list`）：stdout 每行 `name — description`（按 name、再按文件名稳定排序），
  不打印正文。不合规 md：stderr 点名文件 + 问题 + `Fix:`，**该次命令 rc=2（fail-closed），stdout 仍列出合规项**。
- **`--view-* <name>`**（`src/cli/style.rs:380` `view`）：命中合规 md 时用 `print!` **全量原样输出整个 md 文件**
  （含 frontmatter，逐字节，不追加换行）。找不到 name ⇒ rc=2，stderr 点名请求的 name 与可用 name 列表（+`Fix:`）；
  命中不合规 md ⇒ rc=2，点名文件 + 问题 + `Fix:`；同名有合规与不合规文件时优先合规匹配（按文件名排序取首个合规）。
- **退出码**：0 成功（含空/缺目录列表）；1 运行期失败；2 不合规/未知风格或用法错；3 配置错误
  （数据根无法定位 / 风格目录不可读）。与 `ARCHITECTURE/cli.md` 分档一致。

## 4. 修法

### 4.1 代码

- 新增 `src/cli/style.rs`（15787 B）：`Kind`、`Action`、`parse_action:49`、`parse_md:123`、`load_dir:248`、
  `list:332`、`view:380`、`run:449`。解析/读取全部接受 `root: &Path` 参数，单测不依赖环境。
- `src/cli/parse.rs`：新增 `Invocation::Style(Vec<String>)`（:77）与 `"style"` 分派（:195），
  文件 19897 B ≤ 20000 B（原 19991）。
- `src/cli.rs`：`mod style;`（:22），`Invocation::Style(rest) => return style::run(&rest)`（:120）。
- `src/cli/help.rs`：用法段加 `style` 两行（:23-24），新增 `style (...)` 说明段（:148-175），
  退出码补齐（:181-185）。全局 `--help` 与 `style --help` 均覆盖四个 flag。
- 测试：`src/cli/style/tests.rs`（11 条，temp root 单测）、`tests/selftest/style/mod.rs`（7 条，真实二进制 + HOME 隔离）、
  `tests/selftest/main.rs:29` `mod style;`。

### 4.2 安装器两条同步路径

- **源码安装** `scripts/install-from-source.sh`：
  - 源：`docs/plot-style-examples/style1/default-assembly.md`、`default-draw.md`（:33-35）；
  - 目标：`$HOME/svg_grid/style/assembly/default.md`、`$HOME/svg_grid/style/draw/default.md`；`mkdir -p`、`cp -f` 覆盖、幂等；
  - `--no-styles`（:59/:193）跳过并输出 `styles: skipped (--no-styles)`；
  - `--dry-run`（:399-401）打印 `dry-run: would copy <src> -> <dst> and <src> -> <dst>`，不写；
  - `--check`（:258-275）纯读校验两文件存在、非空、frontmatter 合规（`style_problem:117-151`），
    缺失/不合规 rc=2，输出 `FAIL: default <kind> style at <file> is <problem>` 与 `fix:` 行；
  - 正常报告（:435）输出 `styles: default styles in <root> (assembly/default.md, draw/default.md)`；不装 skill。
- **网络安装** `install.sh`：
  - 源：`https://raw.githubusercontent.com/nihaoWX/svg_grid/main/docs/plot-style-examples/style1/default-assembly.md`
    与 `.../default-draw.md`（:20-21）；
  - 目标：`$HOME/svg_grid/style/{assembly,draw}/default.md`（HOME 优先，否则 USERPROFILE；:170-176）；
  - 先下载到临时目录并校验 frontmatter（:325-344），失败 `style download failed` / `downloaded default ... is ...`
    带 `Fix:`，`nothing was installed`，已有风格与 prefix 不动；写入经 `write_style`（:117-130）temp+mv；
  - `--dry-run`（:207-216）打印 style 计划，零下载零写；
  - `--check`（:222-234）只读校验存在/frontmatter，缺失或不合规 rc=2（`styles:    default <kind> style <problem> at <file>`）；
  - 报告（:365-370）`styles: <a> and <d>`，文案改为 binary + two default styles only，不装 skill/fixtures/fonts。
- **网络安装** `install.ps1`：
  - 源：`$Raw/docs/plot-style-examples/style1/default-{assembly,draw}.md`（:65-66）；
  - 目标：`<home>\svg_grid\style\{assembly,draw}\default.md`（HOME→USERPROFILE；:78-88）；
  - `Get-StyleProblem:90-113`、`Install-StyleFile:115-130`（先写 `$Destination.tmp.$PID` 再 `Move-Item`）；
  - DryRun（:150-152）、Check（:225-236，缺失/不合规 rc=2）、下载校验（:312-326，失败带 Fix: 不动已有文件）、
    安装（:334-335）、报告（:374-376）。
- 文档：`ARCHITECTURE/cli.md`（§style 39-77 起）、`ARCHITECTURE/install.md`（两条路径、风格来源、`--no-styles`/`--check`）、
  `README.md`、`docs/install-windows.md`。未改只读文件。

## 5. 测试与验证数字

| 项 | 修前 | 修后 |
|---|---|---|
| `cargo test --offline` | 822 = 507 + 62 + 253 | **840 = 507 + 73 + 260**（+11 单测 / +7 selftest） |
| `cargo fmt --all --check` | — | rc=0 |
| `cargo clippy --offline --all-targets -- -D warnings` | — | rc=0 |
| `svg_grid doctor` | — | **57 pass / 0 fail / 1 skip** |
| `tests/test-install.sh` | 未含风格 | 58 passed, 0 failed |
| `tests/test-install-release.sh` | 未含风格 | 77 passed, 0 failed |
| `R69/test.py` | 修前红 | 62 passed, 0 failed（rc=0） |
| 发布二进制 | — | `target/release/svg_grid` 与 `~/.local/bin/svg_grid` sha256 相同 `00e01b9e…` |

本机实测：`bash scripts/install-from-source.sh` 后 `~/svg_grid/style/{assembly,draw}/default.md` 存在；
`~/.local/bin/svg_grid style --list-assembly-style` → `default — 默认组图风格`；`--list-draw-style` →
`default — 默认调图/出图风格`；`--view-assembly-style default` / `--view-draw-style default` 输出与
`docs/plot-style-examples/style1/default-{assembly,draw}.md` `cmp` 逐字节相同。
默认文件（只读现有）：`default-assembly.md` sha256 `7195adfe…`（20 行，description `默认组图风格`）；
`default-draw.md` sha256 `b67fd675…`（37 行，description `默认调图/出图风格`）。
注：`./install.sh` 实跑在当前远端失败于 style raw URL HTTP 404（远端 `main` 尚未含本轮提交，推送后生效）；
失败路径已验证为安全：带 `Fix:`、不破坏已安装二进制，两侧 sha256 仍一致。

## 6. 变异实跑（≥3 条）

1. `src/cli/style.rs` 的 `view` 输出改 `format!("{}\n", ...)`（多一个换行）⇒ R69 证据 rc=1：
   `A/view-assembly-style prints the whole file byte for byte`、`A/view-draw-style prints the whole file byte for byte` 红。
2. `src/cli/style.rs` 列表含不合规 md 时把 rc 从 2 改为 0 ⇒ R69 证据红：
   `A/list with a bad md is rc=2 fail-closed, names file+Fix:, keeps good rows`、`A/invalid UTF-8 is a non-compliant md (rc=2, file + Fix:)`。
3. `scripts/install-from-source.sh` 跳过两次 `cp -f`（失败调用替换为 `true ||`）⇒ R69 证据红
   `B/install copies both default styles into the data root`、`B/re-run overwrites a modified default style`、
   `B/--check OK reports styles and no skill`；`tests/test-install.sh` rc=1 红
   `default assembly style missing or altered`、`default draw style missing or altered`、`re-run did not restore the default style`。
4. `install.sh` `write_style` 的 `cp -f` 改成写入 `mutated` ⇒ R69 证据红
   `C/install.sh installs the binary and both default styles`；`tests/test-install-release.sh` rc=1 红
   `default assembly style missing or altered`、`default draw style missing or altered`、
   `--check when current (expected rc=0, got rc=2)`、`--check says up to date`、`--check reports the default styles`。

每次变异后均 `cargo build --release --offline` 重建并恢复源码/二进制（最终恢复为 sha256 `00e01b9e…`）。

## 7. 旧证据与回归面

- 本轮改动后跑 `bash docs/PITFALLS/round-data/R49/run_old_evidence.sh`：29 / 68 绿（含 R69 OK）。
  base `64792e2` 同口径 25 / 67 绿；红集一致（R10/R11/R48 在 base 为不稳定红，工作树绿）。
- 因本轮有意更新计数的旧证据（均 rc=0）：`R19`（BASELINE 840、COUNTS 507/73/260，:51/:70-73；
  完整嵌套运行会递归，未单独重跑）、`R57`（:6/:192/:200 → 840/260，实跑 37 passed rc=0）、
  `R64b`（:42-43 → 507/73/260）、`R67`（:408-409 → PASS 840，实跑 83 passed rc=0）。
- 预存红（base 64792e2 同样红，非本轮引入）：`R8/R9`（`src/convert/traced.rs` 49915 B、
  `docs/general-figure-guide/references/02a_svg_grid_assembly.md` 21568 B > 20000）；`R3/R13/R14/R16/R17/R18/
  R20/R21/R24/R26`（嵌套 R8/R9/R15 链）；`R15`（旧断言要求 install.sh `--help` 含 `--no-fixtures/--no-fonts/--no-build`）；
  `R22`（旧期望 install.sh 装 skill 到 `.commandcode/skills`）；`R23`（旧期望无 `install.ps1`）；`R36`（缺
  `/tmp/d5c_eval/panel.svg`）；`R37/R39/R42/R43/R47/R50-R56/R58-R62/R64-R66`（历史 pin 缺失 / 渲染器漂移 /
  旧安装器引用）。其余绿轮：R4-R7、R10、R11、R25、R28-R35、R38、R40、R41、R44-R46、R48、R49、R53、R63、R68。
- `run_old_evidence.sh` 会重写 `docs/PITFALLS/round-data/R49/shim/ran.txt`，本轮已 `git checkout` 还原，未提交。

## 8. 账本与遗留

- 账本：`pitfalls-manager record R69 --repo <repo> --code-before 64792e2 --code-after <commit1>`，
  GitHub issue #8（`[pitfall:blocker] svg_grid style 子命令缺失；安装器未把两个默认风格同步到数据根`）；
  findings 行号来自 `git show <commit1>:file | nl -ba`（见 `R69/meta.toml`）。
  `pitfalls-manager modify R19/R57/R64b/R67 --by R69` 记旧证据更新。报告在 commit1，commit2 `git rm`。
- 遗留：
  - 远端 `main` 尚无默认风格文件，`./install.sh` 真实网络安装需推送后才会成功（失败路径已安全）；
  - `R19` 完整嵌套运行会递归调 R49 历史轮，本轮未完整重跑（只更新精确计数并单跑 R57/R67）；
  - 预存红（见 §7）属 lead/后续轮次处置范围。
- 需要 lead 改的只读文档条目（本轮未改）：
  - `ARCHITECTURE.md:69`（"字体/语料进数据根" → 补默认风格 styles 进数据根）；
  - `ARCHITECTURE.md:81`（树注释 "install.sh / install.ps1 ... # 网络安装器（仅二进制）" → 二进制 + 默认风格）；
  - `PROGRESS.md:4,23,33,74,117`（R1–R68 → R69，安装器"后续需加默认 style 同步"的旧句）。
