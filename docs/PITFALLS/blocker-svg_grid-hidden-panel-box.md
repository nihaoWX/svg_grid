# R68：产物隐藏面板盒 `data-panel-box="main"` 冗余应清除；面板几何回退画布盒与自动 convert 判据解耦

- 轮次：R68（用户 2026-12-20 明确要求清除隐藏面板盒）
- 基线：`6f3a10a`（lead 把用户修改提交为 6f3a10a；其上是 f87fd9b HARNESS PROGRESS 压缩）；修复 commit 见账本 `R68.code_after`
- 证据：`docs/PITFALLS/round-data/R68/{test.py,meta.toml}`（37 checks，A/B/C/D/T 五族；带牙，缺二进制 rc=2）

## 1. 现象

1. **A**：`svg_grid convert` 与 `plot-grid` 的最终产物会发出隐藏 `<rect data-panel-box="main" ... visibility="hidden" pointer-events="none"/>`（根盒、convert 插入盒、组合输入残留盒）。用户 2026-12-20 说它"是多余的，应该被清除"；白底 `#FFFFFF` rect 保留，`clipPath` 内 rect 不动。
2. **B**：面板几何定位依赖面板盒（`geom::find_panel_box` 缺盒报错），没有回退画布盒；自动 convert 只靠"有没有面板盒"判断，去掉盒后已转换/组合产物会被二次 convert（双重缩放）。
3. **C**：`convert` 幂等/self_check/报告等代码点把"恰好一个面板盒"当输出不变量。
4. 几何事实核验：全仓带面板盒的 SVG 共 112 个（108 tracked，4 未跟踪）；108 tracked 文件共 290 个盒子：108 个根盒全部 == 根画布（0 处不一致），182 个非根盒全部位于 `data-svg-grid-cell` 下；4 未跟踪文件 6 个根盒全部 == 画布。历史协议第一面板盒 == 画布成立。

## 2. 复现步骤

```bash
cd <repo>
printf '<svg xmlns="http://www.w3.org/2000/svg" width="100" height="80" viewBox="0 0 100 80"><circle cx="50" cy="40" r="3" fill="#000"/></svg>' > /tmp/bare.svg
svg_grid convert --input /tmp/bare.svg --output /tmp/bare.out.svg --report
grep -o 'data-panel-box="main"' /tmp/bare.out.svg    # 修前 1，修后 0
svg_grid plot-grid --input /tmp/bare.svg --output /tmp/g.svg --width 200 --height 160 --ncol 1 --plot-margin 0
grep -o 'data-panel-box="main"' /tmp/g.svg           # 修前 1，修后 0
printf '<svg xmlns="http://www.w3.org/2000/svg" width="100" height="80" viewBox="0 0 100 80"><rect data-panel-box="main" x="0" y="0" width="100" height="80" fill="none" stroke="none"/><g data-scale="position"><circle cx="50" cy="40" r="3"/></g></svg>' > /tmp/legacy.svg
svg_grid convert --input /tmp/legacy.svg --output /tmp/legacy.out.svg
grep -o 'data-panel-box="main"' /tmp/legacy.out.svg  # 修前 1，修后 0（接受并清除）
```

## 3. 修法

- **面板几何**：`src/geom.rs:21` `find_panel_box_opt` 仅作兼容查询；新增 `src/geom.rs:97` `find_panel_or_canvas_box`：有面板盒用盒，没有则回退 `find_canvas_box`（`viewBox` 4 数优先，否则根 width/height）。`src/plan.rs:196-197` 先取 canvas，再取 panel（后者回退）。
- **产物去盒**：`src/lib.rs:262` 删除根隐藏面板盒发射，白底 rect 保留；`src/lib.rs:298` 组合前 `strip_panel_boxes` 清除输入残留盒。`src/geom.rs:70` / `src/convert/tag.rs:189` 递归清除所有 `<rect data-panel-box="main">`。
- **自动 convert 判据**：`src/plan.rs:167-169` `protocol_marker = has_grid_cells || has_data_scale || find_panel_box_opt.is_some()`，无标记才 `auto_convert`；`src/geom.rs:28` `has_grid_cells`（组合产物）；`src/plan.rs:180-190` 转换后要求 `is_card_product`/`has_grid_cells`/老盒之一，否则明确报错。裸外源 SVG 仍自动 convert。
- **convert 幂等/半成品**：`src/convert/pipeline.rs:59-127`：组合产物（`data-svg-grid-cell`）不二次 convert（有残留盒则清除并写出）；完整转换产物根唯一 `<g data-scale="...">` 幂等；老盒 + `data-scale`（恰一个盒）按兼容接受、去盒、必要时补根 `xy` 后写出；有 `data-scale` 但非完整结构、或老盒无 `data-scale`（半成品）不 `--force` 报 `Incomplete`（rc=1，明确提示 `--force`，不静默双重缩放）；`--force` 重建且仍不写盒。`src/convert/tag.rs:245` `wrap_root_content_in_xy` 不再插盒。
- **输出不变量**：`src/convert/self_check.rs:14-20` 改为要求 0 个面板盒（多于/等于 1 个报错）；`src/convert/tag.rs:132/148/159/171` `count_panel_boxes`/`has_data_scale`/`has_grid_cells`/`is_card_product` 兼容判据；`src/convert/options.rs:20-28` `AlreadyConverted { canvas, svg: Option<String> }`（老盒清除后写出）；`src/convert/cli.rs:192-214/348-365` 输出去盒后的 `svg`、去掉报告 "panel box:" 行、区分 "stripped the legacy panel box and wrote it"/"copied it verbatim"；`src/convert/pipeline.rs:142` 转换路径去盒；`src/warnings/mod.rs:169` 自动转换 note 文案改为 protocol marker；`src/cli/help.rs:10-14` 帮助更新。
- **测试**：更新因去盒失效的断言；新增 R68 覆盖（见 §6）。

## 4. 四列对照（修前 / 修后 / 参考 / 证据）

| 项 | 修前 | 修后 | 证据 |
|---|---|---|---|
| convert 裸 SVG 产物 | 含 1 个隐藏盒 | 不含 `data-panel-box`，单根 `<g data-scale="xy">` | `R68/test.py` A |
| convert 老盒+scale 输入 | rc0 原样复制保留盒 | rc0 接受并去盒写出，stdout "stripped the legacy panel box"；再跑幂等 | A |
| plot-grid 裸 SVG 产物 | 根盒 + 单元格盒共 2 个 | 0 个；白底保留；几何 cx=100 cy=80（2x 画布回退） | B |
| plot-grid 老盒输入 | 输出保留盒 | 0 个，跳过自动 convert，几何同源 | B |
| 已组合产物再组合/再 convert | 会被当裸输入二次缩放（去盒后若按旧判据会坏） | 不自动转换；嵌套 cell wrapper，内部坐标不变；convert 判已转换 | B / B 幂等 |
| 已转换无盒输入 `convert` | —（旧输入有盒） | `--check` compatible，再写过逐字节相同 | A |
| 裸 SVG 仍自动 convert | rc0（旧靠无盒） | rc0，stderr 含 "no conversion protocol marker"+"auto-converted" | B / D |
| 半成品/坏输入 | 老盒无 scale rc1 提示 force | 老盒无 scale rc1；孤立 `data-scale` 不完整 rc1 提示 force；两盒 rc1；`--check` 一致；`--force` 均成功且无盒 | C |
| 测试总数 | 816 = 507 + 62 + 247 | **822 = 507 + 62 + 253**（+6 selftest） | `cargo test --offline` |
| 几何事实 | — | 112 文件带盒；108 tracked/290 盒根盒全==画布；182 嵌套盒在 cell 下；4 未跟踪/6 盒全==画布 | `R68/test.py` D + 本轮脚本 |
| fmt / clippy | — | 均 rc=0 | 本轮 |
| 发布二进制 | — | `target/release/svg_grid` 与 `~/.local/bin/svg_grid` sha256 相同 `131e985a…` | 本轮 |

## 5. 代码改动清单（行号按修复 commit 实测）

- `src/geom.rs:21` `find_panel_box_opt`、`:28` `has_grid_cells`、`:42` `has_data_scale`、`:58` `is_card_product`、`:70` `strip_panel_boxes`、`:97` `find_panel_or_canvas_box`、`:104` `find_canvas_box`。
- `src/lib.rs:262-276` 根盒移除保留白底、`:298` `strip_panel_boxes`。
- `src/plan.rs:167-190` 协议标记与自动 convert 后校验、`:196-197` 画布/面板回退、`:348-355` 自动转换错误文案、`:405` 自动转换 note。
- `src/convert/pipeline.rs:59-127` 幂等/兼容/半成品判据、`:142` 转换路径去盒、`:151-156` Report 去 `panel_box`。
- `src/convert/tag.rs:132/148/159/171/189/245` 判据与清除/包装（不再插入面板盒）。
- `src/convert/self_check.rs:14-20` 要求无面板盒；测试 `:209` `self_check_rejects_any_panel_box`。
- `src/convert/options.rs:20-28` `AlreadyConverted{canvas, svg: Option<String>}`；`:43-48` `Report` 无 `panel_box`。
- `src/convert/cli.rs:11-18` 模块文档、`:128` `--force` 文案、`:192-214` 已转换写出/文案、`:348-365` 报告。
- `src/convert/mod.rs`、`src/convert/error.rs`、`src/convert/geom.rs` 文档/注释同步；`src/warnings/mod.rs:169-171`；`src/cli/help.rs:10-14,109-117`。
- 新测试：`tests/selftest/convert_cli/r68.rs:10` `legacy_panel_box_input_is_accepted_and_stripped` 等 3 条；`tests/selftest/compose/r68.rs:12` `composed_product_has_no_panel_box_and_recomposes_idempotently`；`tests/selftest/autoconvert/mod.rs` 新增 `bare_svg_without_panel_box_auto_converts_and_uses_the_canvas_box`、`legacy_panel_box_input_is_accepted_and_stripped_from_the_product`（共 +6）。
- 更新既有断言：`tests/selftest/convert_cli/mod.rs`、`doctor/convert_cmd.rs`、`layout/mod.rs`、`autoconvert/mod.rs`、`src/convert/pipeline.rs`、`tag.rs`、`self_check.rs`。

## 6. 变异与测试

- 修前二进制 `/tmp/r68_before_bin`（6f3a10a，sha256 `2cacc5bb702f5a108a1f7fdc03c4ab3e6b8f65001a75240a9dd47bbca30cabf7`）上跑 `SVG_GRID_PIN_BIN=/tmp/r68_before_bin python3 docs/PITFALLS/round-data/R68/test.py`：24 passed / 13 failed（rc=1，A/B/C/D 红，T 记录修前行为），有牙。当前 build 37 passed / 0 failed。
- 缺失 `SVG_GRID_BIN` 返回 rc=2，不静默 skip。
- 测试只增不减：816 → 822（+6 selftest），全量 `cargo test --offline` 全绿。
- 变异实跑（本轮）：恢复根盒发射（或跳过 `self_check` 0 盒检查）→ R68 A/C + convert_cli 断言红；`protocol_marker` 去掉 `has_grid_cells` → compose/r68 组合幂等红 + R68 B 红；`find_panel_or_canvas_box` 不回退画布（调用旧 `find_panel_box`）→ R68 B/D 红；`strip_panel_boxes` 空实现 → R68 A/B/C + convert_cli 去盒断言红。（详见 `R68/meta.toml` note。）

## 7. 旧证据与回归面

- 因本轮语义有意变化而更新的旧证据（均已更新并说明）：
  - `R29/R30`：cell 原点反解不再读 `<rect data-panel-box>`，改由 `data-scale="position"` 的圆心反解缩放；rc=0。
  - `R32`：`tagged` 输出基线 sha 由 `ca2f6503…` 改 `53bbd778…`；rc=0。
  - `R18`：输出断言由"含 data-panel-box"改为"不含 data-panel-box 且含 data-scale"；family_one 定向 PASS；完整运行中预存红色见下（dry-run install.sh 断言、嵌套旧轮）。
  - `R3`：锚点改"断言面板数"（02a 已去面板盒必需描述）；仅预存 02a 体积红。
  - `R19`：BASELINE 822 / COUNTS 507/62/253；完整嵌套运行超时（5 分钟），未在报告前跑完。
  - `R57`：docstring/数量 816→822；`R64b`：基线 507/62/253。
  - `R67`：C 族归一化 parity（去盒/XML 声明，231 语料，48 个旧 rc!=0→新 rc=0，唯一归一化差异 `AB-width-2000-del-rect.svg` 旧双重包装），83 checks rc=0。
  - `R63/R64/R65/R66/R66b`：语料 214→231；parity 归一化（去盒、去 XML 声明、空白行归一、旧组合/老盒 rc=1→0 接受、`AB-width-2000-del-rect` 旧内容差异按已披露语义接受、`--report` 去 panel-box 行与 rect 计数/排序差异按语义归一、R66 旧版 stdout 文案）；`R66b` 166 checks rc=0；`R63` 31 checks rc=0；`R65` 仅预存渲染器对照 E 红 + AB 特殊需确认；`R66` 仅预存 d1render image 墨 0 红 + AB 特殊；`R64` 仅预存 d1render 透明底像素对比红（修前基线 /tmp/r68_before_bin 同样红）。
  - `R52`：语料计数 214→231 / 全仓 217→234（user_tests 在 c9dce7d 加入的测量漂移，已在 meta 披露）；G `traced.rs` 体积预存红。
- 预存红色（非本轮引入）：`R8/R9`（`src/convert/traced.rs` 49915 B、`docs/general-figure-guide/references/02a_svg_grid_assembly.md` 21568 B >20000；本轮 02a 从 21775 缩小到 21568，未新增超限文件）；`R18` dry-run 断言（install.sh 已改 release-only，旧期望过时）及嵌套 R8/R9/R13/R14/R17；`R39` D4、`R42` E1（install.sh/scripts/install-from-source.sh 旧引用）；`R36` 缺外部 `/tmp/d5c_eval/panel.svg`；`R54/R56/R59/R60/R61` 缺历史 pin 二进制；`R63` 的 regplot outlined-text 告警（base `bf4f815` 引入，旧 PIP 的 /tmp/r50base 无此告警，已按预存已知例外处理并披露）；`R64/R65/R66` 像素渲染对照差异经 `/tmp/r68_before_bin` 同样红确认属环境 d1render 透明背景/图像支持漂移；`R19` 超时未跑完。最新旧证据全量清单与遗留见 `R68/meta.toml` note。

## 8. 账本

- `pitfalls-manager record R68 --repo /home/nihao/bioagentforge/tools/svg_grid --code-before 6f3a10a --code-after <commit1>`；GitHub issue #7 `[pitfall:blocker] 产物隐藏面板盒 data-panel-box 冗余应清除；面板几何回退画布盒与自动 convert 判据解耦`。findings 行号均来自 `git show <commit1>:file | nl -ba`（见 `R68/meta.toml`）。报告 commit1 提交后按约定 commit2 `git rm`。
- 需要 lead 改的只读文档条目（本轮未改）：
  - `ARCHITECTURE.md:9`（"`<rect data-panel-box="main" .../>` 与 `data-scale` 分组，否则..." → 现应为画布盒/`data-scale` 协议标记；老面板盒仅兼容输入）；
  - `ARCHITECTURE.md:98`（`geom.rs` 描述 "canvas box / panel box 解析" → 可补"面板盒兼容回退画布盒"）；
  - `ARCHITECTURE.md:132`（tag-protocol.md 摘要"面板盒/`data-scale` 五策略" → 面板几何/`data-scale` 五策略）；
  - `ARCHITECTURE/layout.md:57,96`（仍提 `data-panel-box`/`out_panelbox` 作为布局反算/面板盒，属旧表述，需 lead 按新语义复核）；
  - `PROGRESS.md:4,71-72`（R68 进行中 → 已完成状态，lead 自行收口）。
- `docs/general-figure-guide` 与 `tools/manuscripts_skills/general-figure-guide` 已 rsync 同步（diff -rq 空）；仅改 `references/01_canvas_layout.md:86` 与 `references/02a_svg_grid_assembly.md:30,74,149,151`，未动 `docs/nh-figure`。
