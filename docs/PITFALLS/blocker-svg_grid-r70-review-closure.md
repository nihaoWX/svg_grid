# R70b：R70 对抗评审收尾（fail-closed 空段 / 值点名 / 数字更正 / R69 安装器遗留 / 账本锚点）

- 轮次：R70b（R70 对抗评审 PASS（有条件）的收尾；任务书 `/tmp/r70b-dispatch.md`，评审 `/tmp/r70_eval/evidence/REPORT.md`）
- 基线：`006f740`（R70 收口；R70 修复 commit `d72e2a9`）
- 修复 commit：见账本 `R70b.code_after`（本报告随 commit1 提交，commit2 删除）
- 证据：`docs/PITFALLS/round-data/R70b/{test.py,meta.toml}`（63 checks，A/B/C/D/E/T 六族）；`R70/test.py` 保留并收紧（67 checks）
- 不改 R70 功能语义（`--plot-margin` 百分比/联立/字母带/doctor 已独立复核通过）；不改 `PROGRESS.md`/`ARCHITECTURE.md`/`INSTRUCTIONS.md`/`docs/nh-figure/**`

## 1. 现象（R70 评审 P1/P2/P3）

1. **P1-1（阻断）多逗号空段 fail-open**：HEAD `006f740` 上 `--plot-margin 1,2,,3,4` / `,1,2,3,4` / `1,2,3,4,` / `1,2, ,3,4` 全 **rc=0** 并写产物。根因 `src/cli/args_helpers.rs` `parse_f32_list` 的 `.filter(|part| !part.is_empty())` 静默丢弃空段，`parse_margins` 未自查。
2. **P1-2（阻断）负值/错个数文案不点名值**：`-1` ⇒ `values must be non-negative (percent of the canvas axis)`（无 `-1`）；`1,2`/`1,2,3` ⇒ 只有规则句；`-1,2,3,4` 在 R70 上甚至变成 `unknown flag "-1,2,3,4"`。
3. **P2-1 fixture 数字写错**：R70 报告/meta/R70-F8/issue #9 写 `cell 552×441.6→518.4×403.2`、`s 5.52→5.184`；实测 base `600×416 / cell 552×368 / s 2.556` → new `600×400 / cell 585.600×390.400 / s 2.711`。
4. **P2-2 测试计数叙事错**：`layout_tests.rs` R70 实际新增 **4** 条（非 +10）；+14 = 4 layout + 4 `margin_tests.rs` + 6 selftest。
5. **P2-3 R69 安装器遗留未登记**：`ARCHITECTURE/install.md:63` 仍称“检查 UTF-8 可读”；`R69/meta.toml:47` 写“待 R70 修正”。
6. **P2-4 R70 证据 C2 值豁免**：`-1`/`1,2` 被豁免值存在性检查。
7. **P3-1 账本锚点**：R70-F2 `parse_margins` 实为 `src/cli/parse.rs:437-465`（记录 251-265 是可选取值分支）；R70-F6 `src/layout_tests.rs` 新增测试实为 `341-579`（记录 343-543）；R70-F8 `R70/test.py` 实长 601 行（记录 1-60）。

## 2. 复现步骤

```bash
cd /home/nihao/bioagentforge/tools/svg_grid
BIN=./target/release/svg_grid; P=/tmp/r70bwork/p100x80.svg   # 任意合法 100x80 面板 SVG
for v in '1,2,,3,4' ',1,2,3,4' '1,2,3,4,' '1,2, ,3,4' '-1' '1,2' '-1,2,3,4' '-1.2%'; do
  $BIN plot-grid --input "$P" --width 1000 --plan --plot-margin "$v"; echo "rc=$?"
done
# base（有牙）：/tmp/r70_before_bin 对多逗号 rc=0，对 -1/1,2 无 got "..."，对 -1,2,3,4 说 missing value
```

## 3. 三列对照（base `f4a8181` / R70 `006f740` / R70b new）

| 用例 | base `/tmp/r70_before_bin` | R70 `f889caa4…` | R70b new |
|---|---|---|---|
| `1,2,,3,4` | rc=0 写产物 | rc=0 写产物 | **rc=2** `must not contain an empty value between commas, got "1,2,,3,4"` 不写产物 |
| `,1,2,3,4` | rc=0 写产物 | rc=0 写产物 | **rc=2** `got ",1,2,3,4"` |
| `1,2,3,4,` | rc=0 写产物 | rc=0 写产物 | **rc=2** `got "1,2,3,4,"` |
| `1,2, ,3,4` | rc=0 写产物 | rc=0 写产物 | **rc=2** `got "1,2, ,3,4"` |
| `1,,2` | rc=2 个数句（旧） | rc=2 个数句（无数值） | **rc=2** `must not contain an empty value between commas, got "1,,2"` |
| `''` | rc=2 `at least one number` | 同 base | **rc=2** `at least one number, got ""` |
| `' '` | rc=2 `at least one number` | 同 base | **rc=2** `at least one number, got " "` |
| `-1` | rc=2 `non-negative` 无值 | rc=2 `non-negative (percent...)` 无值 | **rc=2** `... , got "-1"` |
| `-0.5` | rc=2 无值 | rc=2 无值 | **rc=2** `got "-0.5"` |
| `-1.2` | rc=2 无值 | rc=2 无值 | **rc=2** `got "-1.2"` |
| `1,2` | rc=2 `one number or four` 无值 | rc=2 `one percentage or four` 无值 | **rc=2** `... , got "1,2"` |
| `1,2,3` | rc=2 无值 | rc=2 无值 | **rc=2** `got "1,2,3"` |
| `1,2,3,4,5` | rc=2 无值 | rc=2 无值 | **rc=2** `got "1,2,3,4,5"` |
| `-1,2,3,4` | rc=2 `missing value for --plot-margin` | rc=2 `unknown flag "-1,2,3,4"` | **rc=2** `non-negative (percent of the canvas axis), got "-1"` |
| `1,-2,3,4` | rc=2 `non-negative` 无值 | rc=2 无值 | **rc=2** `... , got "-2"` |
| `-1.2%` | rc=2 `missing value for --plot-margin` | rc=2 `unknown flag "-1.2%"` | **rc=2** `takes percentages without a '%' sign (e.g. 1.2), got "-1.2%"` |
| `1.2%` | rc=2 `must be a number, got "1.2%"` | rc=2 `without a '%' sign, got "1.2%"` | 同 R70 |
| `10,foo,20,30` | rc=2 `must be a number, got "foo"` | 同 base | 同 base |
| `inf` | rc=2 `finite number, got "inf"` | 同 base | 同 base |

旧 flag 零行为变化（C 族）：`--labels A,B --label-x 1,,2`、`--label-y 0,,1`、`--hjust 0,,1`、`--vjust 1,`、`--ncol 2 --rel-widths 1,,2` 在 R70b 仍 rc=0，`--plan` 与 base 逐字节相同；`--label-x/--label-y/--hjust/--vjust ""` 仍报旧 `at least one number`；`--rel-heights 1,,2` 仍按旧 fail-closed。`-x` 仍 `unknown flag "-x"`；裸 `--plot-margin` 后接 `--plot-margin 2` 仍工作。

## 4. 修法

- **A（`src/cli/args_helpers.rs:106-127`）**：新增 `parse_f32_list_strict`，仅 `parse_margins`（`src/cli/parse.rs:437-469`）使用；空串/纯空白保留 `must be a comma-separated list containing at least one number, got {value:?}`；任一段 trim 后为空 ⇒ `must not contain an empty value between commas, got {value:?}`；旧 `parse_f32_list` 不改，旧调用方 lenient 语义不变。
- **B（`src/cli/parse.rs:448-467, 477-488`）**：负值先找违规 token 报 `got {bad:?}`；个数错报 `got {value:?}`；`is_number_list_token` 让负列表/`-1.2%` 进入 `parse_margins` 而不是被当 unknown flag/missing value（`-x` 不在内，仍 unknown flag）；`parse_plot_grid` 的可选值分支 `:251-265` 仅把该判断加进 guard。
- **C/D（文档/计数）**：`R70/meta.toml` 更正 fixture 数字、`+4 layout`、67 checks、`856/511/79/266`、旧证据 28/70 如实注记；`R19/test.py` BASELINE 856 / main 79 / +4 layout 注释 / R70b +2 main；`R57` `856 = 511 + 79 + 266`；`R64b` main 79；`R67` `PASS  856`；`tests.rs` 原 `-1`/`1,2` 两条用 `margin_tests.rs` 覆盖并保留原 `usage_error` 调用。
- **E（文档如实 + 低风险守卫）**：`ARCHITECTURE/install.md:63,101` 改为“frontmatter 结构检查（首行 ---/闭合/name+description 非空；ASCII 空白 trim、不做 UTF-8 校验）；完整 UTF-8+Unicode trim 契约由 `svg_grid style --list-*` 承担；差异登记 R69 评审 P1-2”；`R69/meta.toml:47` 改“R70 未修，R70b 仅做文档如实并登记为遗留”。顺手：`install.sh:93`、`scripts/install-from-source.sh:122-125` 对不可读风格返回结构化 `unreadable`（不再 raw `awk: fatal`）；`tests/test-install.sh` 62 checks、`tests/test-install-release.sh` 80 checks。`install.ps1` 不改（无 pwsh）。
- **F（证据）**：新增 `docs/PITFALLS/round-data/R70b/{test.py,meta.toml}`（63 checks）；`R70/test.py` C2 去 `-1`/`1,2` 豁免，加多逗号/空白段/负列表/`-1.2%`/`1,2,3,4,5` 共 14 条 C2 用例（总 67 checks，base 25/42）。账本 `R70b` findings 逐条记录（含锚点更正，`related` 挂 R70-F2/F6/F8）；`modify R70/R69/R19/R57/R64b/R67 --by R70b`；`check` rc=0、`verify` 38 checks rc=0。
- **G（门禁）**：`cargo test --offline` 856 = 511 lib + 79 main + 266 selftest（R70b +2 main，0 删除）；`cargo fmt --check` rc=0；`cargo clippy -D warnings` rc=0；`scripts/install-from-source.sh` 装机后 `target/release` 与 `~/.local/bin` sha256 同为 `a31c3991d2e1e3719f277f23c08c3c459fd9f8d58a8a2fcd911cf13b33218baa`；`doctor` 57 pass/0 fail/1 skip。

## 5. 验证命令与数字

| 项 | 结果 |
|---|---|
| `cargo test --offline` | **856 = 511 lib + 79 main + 266 selftest**，0 failed（R70b +2 main） |
| `R70b/test.py` 默认 | **63 passed, 0 failed** rc=0 |
| `R70b/test.py` pin `/tmp/r70_before_bin` | **37 passed, 26 failed** rc=1 |
| `R70b/test.py` `SVG_GRID_BIN=/nope` | rc=2（missing SVG_GRID_BIN: /nope） |
| `R70/test.py` 默认 | **67 passed, 0 failed** rc=0 |
| `R70/test.py` pin | **25 passed, 42 failed** rc=1 |
| `R70/test.py` `SVG_GRID_BIN=/nope` | rc=2 |
| `svg_grid doctor` | **57 pass, 0 fail, 1 skip** |
| `tests/test-install.sh` / `tests/test-install-release.sh` | 62 passed / 80 passed |
| sha256 | `target/release/svg_grid` = `~/.local/bin/svg_grid` = `a31c3991d2e1e3719f277f23c08c3c459fd9f8d58a8a2fcd911cf13b33218baa` |

**语料与 fixture**（对 base `/tmp/r70_before_bin`）：`git ls-files 'tests/**/*.svg'` = **231**；`convert --check` 231/231 0 差；`convert --input ... --output` 229/229 输出逐字节 0 差，另 2 个（`tests/fixtures/matplotlib/mathtext.svg`、`tests/mpl_dialect/failclosed_rotated_mathtext.svg`）base/new 同 rc=1 无输出（同一“不兼容”原因）；**58** fixture `plot-grid --width 600 --ncol 1 --plan`：57 个可运行（`matplotlib/mathtext` base/new 同 rc=2），全部 57 个 base `canvas 600x416 / cell 552x368 / s=2.556x2.556` → new `canvas 600x400 / cell 585.600x390.400 / s=2.711x2.711`（公式逐一核对 0 异常），`--plot-margin 0` **57/57 逐字节 0 差**；`--plan` 57/57 仅上述预期差。R70b A/B 只影响非法 `--plot-margin`，合法语料 0 影响。

**旧证据**：`bash docs/PITFALLS/round-data/R49/run_old_evidence.sh` 主树实跑 **28 / 70 绿**（38 FAIL + 4 MISSING：R62b/R64b/R66b/R70b；harness 的 sed 对以 `b` 结尾目录名未剥前缀致路径双拼 `docs/PITFALLS/round-data/docs/PITFALLS/round-data/R.../test.py`）。绿轮：R3–R7、R10、R11、R25、R28–R35、R38、R40、R41、R44–R46、R48、R49、R53、R55、R57、R70。红为 `/tmp` 重置后引脚/基线/渲染器缺失（如 R63–R69 缺 `/tmp/r50base`/`/tmp/r69_before_bin` 等）及预存 R8/R9（`traced.rs` 49915 B 等）；R57 单独实跑 rc=0。harness 改写的 `ran.txt` 已 `git checkout` 还原，未提交。

## 6. 变异实跑（全部先 `cargo build --release --offline`，后恢复源码/二进制）

1. **M1** `parse_margins` 改回 lenient `parse_f32_list` ⇒ R70b rc=1 **12 failed**：A1×6（六个空段均 rc=0 并写产物）、A2×3（空串/空白丢了 `got`）、A5、B1 `''`、C4。
2. **M2** 去掉负值与个数句的 `got {bad:?}`/`got {value:?}` ⇒ rc=1 **6 failed**：B1 `-1`/`-0.5`/`-1.2`/`-1,2,3,4`/`1,-2,3,4`、B2。
3. **M2b** 只去掉个数句的 `got {value:?}` ⇒ rc=1 **3 failed**：B1 `1,2`/`1,2,3`/`1,2,3,4,5`。
4. **M3** 去掉 `|| is_number_list_token(value)` ⇒ rc=1 **2 failed**：B1 `-1,2,3,4`、`-1.2%`（退化成 `unknown flag`）。
5. **M4** 去掉 `parse_f32_list_strict` 空段检查 ⇒ rc=1 **7 failed**：A1×6 + C4（文案退化成 `must be a number, got ""`）。
6. **M5** 把 R70b 证据 A1 断言改弱为 `rc==0` ⇒ rc=1 **6 failed**：A1×6。
   每次恢复后 `target/release/svg_grid` sha256 回到 `a31c3991…33218baa`。

## 7. 账本、issue 与遗留

- 账本：`pitfalls-manager record R70b --repo . --code-before 006f740 --code-after <commit1>`；21 条 findings（对应 `R70b/meta.toml` closures）：F1 `src/cli/parse.rs:parse_margins`（严格空段+值点名+负列表 token）、F2 `src/cli/args_helpers.rs:parse_f32_list_strict`、F3 `src/cli/margin_tests.rs`、F4 `ARCHITECTURE/install.md`、F5–F8 `R19/R57/R64b/R67` 计数快照、F9 `R69/meta.toml` 遗留登记、F10 `R70/meta.toml` 数字/计数/旧证据、F11 `R70/test.py` C2 去豁免、F12 `install.sh:style_problem` 不可读守卫、F13 `scripts/install-from-source.sh:style_problem`、F14/F15 安装器测试、F16 `R70b/test.py`、F17 `R70b/meta.toml`、F18 本报告；F19/F20/F21 为账本锚点更正（`related` 分别挂 R70-F2/F6/F8：parse_margins 437-465 + 可选值分支 251-265；layout_tests 4 条测试 341-579；R70/test.py 601 行）。
- `pitfalls-manager modify R70 --by R70b --commit 006f740`（`R70/test.py`、`R70/meta.toml` 变）、`modify R69 --by R70b --commit 006f740`、`modify R19/R57/R64b/R67 --by R70b --commit 006f740`；`check --repo .` rc=0；`verify` 通过全部 section（ledger / contract / readonly / evidence；evidence 段要求 `PITFALLS_MANAGER` 指向本工具二进制）。
- issue **#9**：`gh issue comment 9` 贴更正数字与 R70b 修复摘要（commit1 hash、856 测试、证据 63/37+26/rc2），随后 `gh issue close 9`。R70b 不新建 issue（复用 #9 为 report 条目，findings report 写 `#9`）。
- **遗留/known issues（本轮不修，按派单登记）**：
  1. shell/ps1 风格校验不做 UTF-8 校验、只 ASCII trim（R69 评审 P1-2）：`install.sh:style_problem` 与 `scripts/install-from-source.sh:style_problem` 仍用 awk 字节检查；完整 UTF-8 + Unicode trim 契约仅 CLI `svg_grid style --list-*` 有。建议：shell 先 `iconv -f UTF-8 -t UTF-8 >/dev/null 2>&1` 验证或委托已装二进制 `style --list-*`；ps1 需 pwsh 验证后再改。
  2. Unicode 空白-only 的 `name:`/`description:` 在 shell 侧视为非空（ASCII trim 只去 ` \t\r`），CLI 视为空；同上修法。
  3. `install.ps1` 未同步 `unreadable` 守卫/未加测试（无 pwsh 环境）；源码安装器同步风格仍是 `cp -f` 非原子/非事务（R69 评审 P2-2 遗留）；网络 `install.sh` 的 `write_style` 已是 temp+mv。
  4. `--view-*` 用 `print!`，broken pipe（如 `| head -1`）时可能 panic/非零（R69 评审 P2-3 遗留）；建议改 `write_all` 并吞 EPIPE。
  5. symlink/FIFO 风格文件：shell 侧只查 `-e/-r/-s` 并跟随 symlink、`-s` 对 FIFO 可能阻塞（R69 评审 P2-1/P2 遗留）；建议用 `find -maxdepth 1 -type f` 或 `test -L` 显式拒绝/约定。
  6. 相对/空白 `HOME`：CLI 返回 rc=3 不落相对路径，但 `install.sh` 对相对 HOME 行为不同（R69 评审 P3-3 遗留）；`R69/test.py` 的 TMP 清理（P3-6）未改。
  7. `convert --check` 2 个 mathtext fixture 在 base/new 都是 rc=1（预存不兼容，非本轮引入）；R8/R9 预存超限（`traced.rs` 49915 B；`02a` 指南 21568→已压缩历史）在 base 同红。
  8. 旧证据 harness 的 `MISSING` 为脚本清单 sed 对 b 后缀目录名未剥前缀（`R62b/R64b/R66b/R70b`）的既有 harness 瑕疵；本轮未改 harness（只跑并如实记录）。
- 需要 lead 改的只读文档：`PROGRESS.md`（R70b 状态、Known Issues 上述 1–6 条）；`ARCHITECTURE.md` 无需改（本轮未发现新过强句）。
