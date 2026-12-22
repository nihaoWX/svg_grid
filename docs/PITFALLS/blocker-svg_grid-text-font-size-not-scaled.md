# R71：`<text>`/`<tspan>` 的 `font-size`/`textLength` 随面板缩放（契约变更）

- 轮次：R71（用户 2026-12-19 报告 `tests/user_tests/2026-12-19/README.md`，`INSTRUCTIONS.md` §「svg_grid对各种元素的行为」）
- 基线：`bd25800`（修复前；预建二进制 `/tmp/r71_before_bin/svg_grid`，sha256 `a31c3991…33218baa`）
- 修复 commit：见账本 `R71.code_after`（本报告随 commit1 提交，commit2 删除）
- 证据：`docs/PITFALLS/round-data/R71/{test.py,meta.toml}`（80 checks，A/B/C/D/T 五族）；issue https://github.com/nihaoWX/svg_grid/issues/10
- 不改 `PROGRESS.md` / `INSTRUCTIONS.md` / `tests/user_tests/2026-12-19/README.md`；`ARCHITECTURE.md` 只改决策表一行（仍 ≤20000 B）

## 1. 现象与旧契约

用户原话：「预期行为应该是 svg_grid 怎么放缩 svg 在视觉上是差不多的，就像是一张图片那种放缩一样」。`--width` 默认 vs `--width 2000` 的 pandamap 双面板图例：几何放大 1.667 倍，`<g data-scale="position">` 包裹的图例文字保持 16/10/9（无单位 style），溢出格子。根因：`src/transform/walk.rs` 只对 `body && text|tspan` 调 `rewrite_scaled_length(..., Uniform)`，普通面板 `<text>` 的 policy 为 `Xy` 却从不缩 font-size；且 `convert` 把每个 `<text>` 包进 `data-scale="position"`，而 `length_scale_factor` 对 `Position` 返回 `None`。旧契约（R58）：「font-size 在任何策略下都不缩放（只缩定义体 font-size）」。本轮有意替换为新契约：**文字随面板缩放**。

## 2. 新契约（决策，不再重审）

1. **策略映射**（`src/transform/text.rs::text_scale_factor`，独立于 `length_scale_factor`）：`xy`→`sqrt(|sx·sy|)`（几何平均，与 `stroke-width` 的 `LengthAxis::Uniform` 一致）；`x`→`sx`；`y`→`sy`；`position`→**也缩文字**，用几何平均；`none`→`None`（只平移）。定义体仍按 `body_policy`（`xy→Scale`、`x→ScaleX`、`y→ScaleY`、`position/none→None`）：viewBox pattern body 保持 12，position 宿主 pattern body 保持 12，xy 宿主 userSpace pattern body 12→24（R58 原样）。`Scale`/`ScaleX`/`ScaleY` 与 `xy`/`x`/`y` 同式。
2. **只动文字**：`circle r`、`ellipse rx/ry`、`stroke-width` 在 `position`/`none` 下仍不缩放（`tests_r58.rs` 与 `tests_r71.rs` 钉住）。
3. **属性与内联 style 同一因子**：`font-size`、`textLength` 属性 + `style="font-size: …"`；只乘无量纲或 `px` 后缀，**保留后缀**（`50px`→`100px` 在 s=2）；不可解析值（`abc`/`bogus`）原样、rc=0（旧 lenient 行为不退化成硬错）；非有限绝对长度走 W7 note（`note_non_finite`），溢出走 `note_overflow`。
4. **相对单位不乘**：`1.5em`、`120%` 等原样（SVG 里相对父/初始字号，乘了会双重缩放）；style 走新的 `src/style.rs::scale_font_length_report`（`absolute_only=true`），属性走 `is_absolute_text_unit`（空后缀或 `px`）。
5. **R58 body 缩放与面板文字共用一条路径**：`walk.rs` 对所有 `<text>`/`<tspan>` 调 `rewrite_text_lengths`（去掉 `body &&` 门控；定义体 `policy` 已由 `body_policy` 折成 `Scale/ScaleX/ScaleY/None`）。R58 旧代码 `rewrite_scaled_length(..., LengthAxis::Uniform)` 原会把 `1.5em` 乘成 `3em`、`px` 后缀 strict parse 失败；新路径统一修正，`tests_r58.rs` 的 viewBox/position pattern body 测试保留 12。
6. **`--labels` 字母不二次缩放**：`src/labels.rs` 在 `transform_svg` 之后追加，`font-size` = `SizeSpec::resolve(canvas_width)`（默认 2.7% 画布宽：1000→27.027、1200→32.432、2000→54.054）；输出字节显示 xy/position 变换没有乘它。
7. **`convert` 的 tag 策略不改**：`<text>` 仍包 `data-scale="position"`；注释与 hint 更新为「text scales with the cell, but point radius and `stroke-width` do not」。hint 重写为 159 字符（语料最长 175），`warnings.md` 与 `R25/test.py:342` 从 182 字符同步为 159。
8. **警告 note 诚实重写**：`NOTE_FONT_SIZE = "font-size/textLength scale with the panel: uniform rescale keeps text proportional, but cells past a 1 % aspect change are stretched so one glyph size cannot keep both axes."`（保留 `are stretched` 供 R9/R63 匹配；W1/W2 数字不变，仍解释拉伸/缩放为何重要）。

## 3. 四列测量（base `/tmp/r71_before_bin` / new / oracle）

渲染：`/tmp/d1_eval/render/target/release/d1render`，`D1_FONT_DIR=fontlib`，scale 1；oracle = 白底 `<g transform="scale(sx sy)">` 包源内容；源 100×80（各向异性 60×40），cell 200×160（各向异性 240×200）。`xor` = 不同像素数/最大差；`ink` = 灰 <128 像素数。

| 用例 | base xor / ink | new xor / ink | oracle ink | 结论 |
|---|---|---|---|---|
| xy 面板 `<text … font-size="12">Hello` | 519 / 87 | **0 / 327** | 327 | 精确（12→24） |
| position 面板同源（convert 包法） | 519 / 87 | **0 / 327** | 327 | 精确（12→24） |
| none 面板 | 578 / 87 | 578 / 87 | 327 | 不缩放（只平移，contract 如此） |
| position inline `font-size: 12px` | 519 / 87 | **0 / 327** | 327 | 精确（12px→24px） |
| position `<tspan font-size="12">` | 519 / 87 | **0 / 327** | 327 | 精确（12→24） |
| xy `font-size=12 textLength="50px"` | 551 / 88 | **0 / 323** | 323 | 精确（50px→100px，保留 px） |
| xy definition pattern body（userSpace） | 0 / 1092 | 0 / 1092 | 1092 | 不变（12→24，R58 原样） |
| position aniso 60×40→240×200（sx=4,sy=5） | 1966 / 87 | 2539 / 1630 | 1621 | **残余**：几何平均 12→53.666，xor 2539 maxdiff 255，ink 1630 vs 1621；一个标量字号无法同时匹配两轴（见 §5） |
| xy `font-size="1.5em"` | 1027 / 188 | 1027 / 188 | 728 | 原样（不乘；oracle 里 browser 按初始 16px 渲染 1.5em=24 再 ×2=48，语义上不同源，残余如实） |
| xy style `font-size: 120%` | 711 / 127 | 711 / 127 | 440 | 原样（不乘，避免双重缩放；残余如实） |
| convert 产物→plot-grid 2× | — / 167 | — / **407** | — | text 12→24，circle r=5 不动 |
| 58 fixtures `--plan` | — | 58/58 字节相同 | — | 无结构变化 |
| 用户双面板默认宽度（canvas 1200×640） | ink 18776，图例 16/10/9 无单位 | ink 16064，图例 **11.173px/6.983px/6.285px** | — | 文字随画布缩（1200/2000×2000 基准） |
| 用户双面板 `--width 2000`（canvas 2000×1067） | ink 44562，图例 16/10/9 | ink 46303，图例 **18.622px/11.639px/10.475px** | — | 比率 1.6667 = 2000/1200 |
| `--labels` 字母（2.7% 画布宽） | 32.432 / 54.054 | 32.432 / 54.054 | — | 不变（transform 后生成，不二次乘） |

用户用例几何：bbox 默认 `(15,3)-(1161,556)` in 1200×640，`--width 2000` `(24,5)-(1936,927)` in 2000×1067，宽比 1.652 ≈ 1.667；图例字号比恰好 18.622/11.173 = 1.6667。

**各向异性诚实说明**：单标量 `font-size` 在 `sx≠sy` 的格子里不可能同时保持两轴字形比例（oracle 是 `scale(4 5)`，字形被非均匀拉伸）。本仓库既有 house rule 是 `stroke-width` 用 `LengthAxis::Uniform` 几何平均 `sqrt(sx·sy)`，R71 文字沿用同一规则（53.666 = 12·sqrt(20)）。残余 xor 2539/ink 1630 vs oracle 1621 已由证据 B 族钉住，不宣称「固定」。精确做法（给该 text 追加 `transform="scale(1 k)"` 或按轴拆字号）不做，登记为遗留。`s≈1` 或等比缩放（`xy`/`position` 常见情形）时精确。

**相对单位诚实说明**：`1.5em`/`120%` 保持源字节（不乘）。若按数值盲乘 `120%→240%` 会双重缩放；oracle 里 em/% 相对 16px 初始字号渲染是另一语义，xor 残余如实记录（B em 188 vs 728，pct 127 vs 440），它不是本轮要修的行为。

## 4. 修法（文件与行号，以 `git show <commit1>:<file>` 为准）

- **新 `src/transform/text.rs`**（5858 B）：`text_scale_factor`（`:38-57`，`Xy|Scale|Position→几何平均`、`X|ScaleX→sx`、`Y|ScaleY→sy`、`None→None`）；`rewrite_text_lengths`（`:61-85`：对 `font-size`/`textLength` 属性走 `rewrite_text_attr`，对 style 走 `scale_font_length_report`，kept 记 passthrough）；`split_length`（`:94-113`，最长数值前缀 + 后缀）、`is_absolute_text_unit`（`:115-117`，仅空或 `px`）、`rewrite_text_attr`（`:119-157`，相对/乱码原样，非有限 W7，`scaled_finite` 溢出 note）。
- **`src/transform/walk.rs`**（`:142-157` 新行号）：去掉 `body &&` 门控，所有 `text`/`tspan` 调 `rewrite_text_lengths`；`body_policy` 不动（`:27-49`）；`transform_element` 签名与策略选择不动。refactor 挂 `related: R58-F5`（`walk.rs::transform_element` 引入 body 门控的那条）。
- **`src/style.rs`**：新增 `scale_font_length_report`（`:44-52`，`scale_length_inner(..., absolute_only=true)`）；`rewrite_declaration`/`scale_value`/`scale_token` 增加 `absolute_only: bool`（`:59,99,115,159`），`scale_token` `:187` `if absolute_only && !(suffix.is_empty() || suffix == "px") { return None; }`；旧 `scale_length_report`（`:30-38`）行为不变（其他属性仍盲乘后缀）。
- **`src/transform/mod.rs`**：`mod text;`。
- **警告/文案**：`src/warnings/mod.rs:136-145` `NOTE_FONT_SIZE` 重写；`src/warnings/scale.rs:1-9` 注释更新（W1 `scaled by the layout` / W2 `stretched:` 短语未改，codes.rs 未改）；`src/cli/help.rs:10-12`；`src/convert/mod.rs:39-42`、`traced.rs:1-13`、`units.rs:19-27`、`finite.rs:129-137` 注释；`src/convert/cli.rs:378-385` hint 改为 159 字符。
- **测试**：新增 `src/transform/tests_r71.rs`（13 条：策略表、xy/position font-size、style、tspan、textLength px/裸、em/%、乱码、非有限 W7、position 点径/描边不变）；`src/transform/tests_r58.rs` 两条 `never_scaled` 原地改为 `scales_with_the_panel`（xy 12→24、style 12px→24px），position pattern body 保留 12；`tests/selftest/compose/plot_grid.rs:513` 离格标题 position 12→24；`tests/selftest/compose/normalize.rs:172` 注释更正（normalize 路径 textLength 仍不动，s=1 仍 12）；`tests/selftest/warnings/mod.rs:129` 注释；`src/cli/doctor/tests.rs:485` 样例文案。
- **文档/指南**：`ARCHITECTURE/tag-protocol.md:12-25,47-55`（新契约）；`ARCHITECTURE/layout.md:75-102` §4 重写（去掉「协议不缩放 font-size 的必然要求」）；`ARCHITECTURE.md:61` 决策行；`ARCHITECTURE/warnings.md:45,69-73`；`docs/general-figure-guide/{SKILL.md,references/01_canvas_layout.md,references/02a_svg_grid_assembly.md}`（02a 19932 B ≤20000）；镜像 `tools/manuscripts_skills/general-figure-guide/`（另一仓 dirty，未提交；`diff -rq` 为空）。
- **旧证据快照**：`R19/test.py` BASELINE 856→869、COUNTS lib 511→524、注释「R71 加 13 条」；`R57` `869 = 524 + 79 + 266` / `== baseline == 869`；`R64b` lib 524；`R67` `PASS  869`；`R70b` D1/D2；`R25/test.py:302` note 前缀 + `:342` 159 字符。

## 5. 测试计数与门禁

| 项 | 结果 |
|---|---|
| `cargo test --offline` | **869 = 524 lib + 79 main + 266 selftest**（基线 856 = 511 + 79 + 266；R71 +13，无删除） |
| `cargo fmt --all --check` | rc=0 |
| `cargo clippy --offline --all-targets -- -D warnings` | rc=0 |
| `scripts/install-from-source.sh`（注意：`install.sh` 是网络安装器，在本机无管道访问 GitHub 时 404；源码路径安装后） | `target/release/svg_grid` = `~/.local/bin/svg_grid` = `600bf81602abfa53d5d94a46885855b049086ac796e9f3ab1244aa7b7c815160` |
| `svg_grid doctor` | **57 pass, 0 fail, 1 skip** |
| `R71/test.py` 默认 | **80 passed, 0 failed** rc=0 |
| `R71/test.py` pin `/tmp/r71_before_bin/svg_grid` | **59 passed, 21 failed** rc=1 |
| `R71/test.py` `SVG_GRID_BIN=/nope` | rc=2（missing SVG_GRID_BIN 静默不跳过） |
| 符号链接指向 pin | 59 passed, 21 failed rc=1（fail-closed） |

## 6. 语料对比（对 base `/tmp/r71_before_bin`，按契约逐项解释）

- **`tests/**/*.svg` 共 237 个 `convert --input … --output` + `--report`**：237/237 输出逐字节相同（convert 不执行 transform，文字不动）；仅 stderr/report 的 hint 一行因文案重写不同（159 vs 182 字符），属预期。
- **58 fixtures `plot-grid --width 600 --ncol 1 --plot-margin 0`**：2 个字节相同（`ggplot2/polygon`、`matplotlib/patches`）+ `matplotlib/mathtext` 双方 rc=2 无输出，**55 个不同**；把输出里的 `font-size`/`textLength` 数值正则归一后 **55 个全部只剩数值字号差**，例如 panel 12→33.3/24 等，比例 = cell/panel 的 s（~2.78），无坐标/结构/其他属性差。这正是新契约（position/xy 面板文字随面板放大）。`--plan` 58/58 相同，stderr 相同（除 hint 文案）。
- 证据 B 族另用 `convert → plot-grid` 双倍测：`font-size` 12→24、`circle r` 保持 5（ink 167→407）。R58 语料级结论保持：定义体 policy 不变（viewBox pattern 12、position pattern body 12、xy body 24）。

## 7. 变异测试（全部实跑红，跑后恢复；恢复后源码与 `/tmp/r71mut/*.bak` diff 为空，release 重建 sha 回到 `600bf816…`）

| 变异 | 红测试 |
|---|---|
| M1 `text_scale_factor` 的 `Position` 返回 `None` | 7 条：`position_panel_text_font_size_scales`、`position_panel_text_style_font_size_scales`、`position_still_leaves_radius_and_stroke_width_unscaled`、`text_length_scales_and_keeps_the_px_suffix`、`text_scale_factor_policy_table`、`tspan_font_size_scales_under_xy_and_position`、`x_and_y_policies_use_their_own_axis_factor` |
| M2 `xy` 文字因子用 `sx` 而非几何平均 | 2 条：`text_scale_factor_policy_table`、`x_and_y_policies_use_their_own_axis_factor` |
| M3 style 路径不处理（`if let Some(factor) = None::<f32>`） | 4 条：`tests_r58::panel_text_style_font_size_scales_with_the_panel`、`tests_r58::pattern_body_style_font_size_scales`、`text::tests::position_panel_text_style_font_size_scales`、`text::tests::xy_panel_text_style_font_size_scales_keeping_px` |
| M4 `textLength` 只接受裸数值（不认 `px`） | 1 条：`text_length_scales_and_keeps_the_px_suffix` |
| M5 `em/%` 被乘（`absolute_only` 检查关闭） | 1 条：`relative_font_size_units_are_left_verbatim` |
| M6 `None` 因子 `Some(1.0)`（none 仍缩放） | 2 条：`relative_font_size_units_are_left_verbatim`、`text_scale_factor_policy_table` |
| M7 `font-size` 属性不处理（只 style） | 12 条：`tests_r58` 的 clipPath/mask/pattern/panel/tspan 一组 + `tests_r71` 文字测试 |

未削弱/删除任何测试以让变异变绿。

## 8. 旧证据与账本

- 旧证据主树 `docs/PITFALLS/round-data/R49/run_old_evidence.sh` 实跑 **27/70 绿**；本轮改动的 R19/R57/R64b/R67/R70b 自身通过（R58 默认需 `/tmp/r50base` 缺失，`SVG_GRID_OLD_BIN=/tmp/r71_before_bin/svg_grid` 时 33 failed 属其有牙；R25 `hint`/note 同步后通过）；其余红为 /tmp 引脚缺失（R67 等）、预存 `src/convert/traced.rs` 49915→50073 B 超限（base 已红）、R23 的 `install.ps1` 存在等环境/预存问题，如实披露；未放宽任何 exact-count 门禁。
- 账本：`pitfalls-manager record R71 --repo . --from-json <json>`，20 findings（R71-F1..F20，见 `meta.toml` closures）；`modify` R19/R25/R57/R64b/R67/R70b --by R71；`check --repo .` rc=0（空输出）；`verify` 38 checks rc=0。
- issue #10：创建并记录报告；R71 修复摘要随后评论并关闭。
- commit1（修复 + 本报告，`R49/shim/ran.txt` 仍未动）；commit2 `git rm` 本报告 + 追加 `R71 OK` 到 `docs/PITFALLS/round-data/R49/shim/ran.txt`。
- 需要 lead 改的只读文档：`PROGRESS.md`（R71 状态、测试数 869 = 524 + 79 + 266、遗留：各向异性残余、em/% 语义、`traced.rs` 预存超限）；`ARCHITECTURE.md` 已改决策行。
