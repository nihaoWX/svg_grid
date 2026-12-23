# [pitfall:blocker] R75：R74 评审 P2-1/P2-2/P3 修复（无 viewBox `<symbol>` position 字号、verbatim 定义体 W7 扫描、domains 直接单测与文档/旧证据同步）

- 仓库：`/home/nihao/bioagentforge/tools/svg_grid`
- 基线：`af36e0d`（R74 收口 + HARNESS PROGRESS）；修复 commit 见账本 R75 `code_after`
- 报告：issue #14

## 现象
1. **P2-1（R74 新引入）**：`src/transform/walk.rs:158`（af36e0d）的 `is_def = body || defs::is_definition(element) || element.name == "symbol"` 无条件把 `<symbol>` 当定义体。无 `viewBox` 的 `<symbol>` 不是 verbatim（`domains::definition_body_is_verbatim` false），于是 `text_policy = body_policy(Position) = None`：symbol 自身 `font-size="12"` 在 `position` 下保持 12，其体内无自有字号的 `<text>` 继承 12，而有自有 `font-size="12"` 的 `<text>` 走 `policy` 缩成 24；嵌套 `<g font-size="12">` 也 24。renderer oracle（源图加 `transform="scale(2)"`）：`/tmp/r74_before_bin/svg_grid` d1render xor (0,0)、R74 base/new 均 (127,255)（ink 23 vs oracle 91）。R74/test.py A 族与 `src/transform/tests_r74.rs` 把错误期望 12 钉住。
2. **P2-2（W7 契约缺口）**：`ARCHITECTURE/warnings.md:79` 称定义体 `<text>/<tspan>` 非有限 `font-size`/`textLength` 在 `position`/`none` 仍报 W7；实测 verbatim 定义体（viewBox pattern、objectBoundingBox mask/clipPath、markerUnits=strokeWidth 等）因 `walk.rs` 提前 `return Ok(())` 不递归，子 `<text>` 不进 `rewrite_text_lengths`，new/pin/base 全静默（pattern-vb nan xy、mask-obb nan position stderr 均为空）。
3. **P3-1**：`domains.rs::definition_body_is_verbatim`（`src/transform/domains.rs:167-187`）无直接单测（`cargo test --lib definition_body` → 0 tests）。
4. **P3-2/P3-5/P3-6**：`ARCHITECTURE/layout.md:81` 仍写四标签、未同步 R74；`tag-protocol.md:19` 只写 `markerUnits="strokeWidth"` 未写非法值回落，未写无 viewBox `<symbol>` 的行为；`<symbol>` 在 `<defs>` 外（根下）new/pin 均 12（未进 slot 引用传播，按所在位置继承策略），与 `<defs>` 内随引用实例 24 不同，文档未写明。
5. **P3-3/P3-4**：`R19/test.py` 的 R18 嵌套 2 FAIL 为预存环境红（install.sh --dry-run 只装一个二进制），R74/meta 未注记；`R74/test.py` C6 为字符串匹配弱断言（可选改真实解析）。

## 复现步骤
```bash
cd /home/nihao/bioagentforge/tools/svg_grid
# P2-1（af36e0d 或 /tmp/r74_before_bin/svg_grid）：
#   <defs><symbol id="s" font-size="12"><text x=10 y=40>A</text></symbol></defs>
#   <g data-scale="position"><use href="#s"/></g>  ⇒ symbol fs 12，子 text 继承 12；
#   d1render oracle（源图 transform="scale(2)"）xor (127,255)
SVG_GRID_BIN=/tmp/r74_before_bin/svg_grid python3 docs/PITFALLS/round-data/R75/test.py   # 有牙 47 pass/9 fail rc=1
# 新证据默认全绿、缺二进制 fail-closed：
python3 docs/PITFALLS/round-data/R75/test.py                                          # 56 pass / 0 fail rc=0
SVG_GRID_BIN=/nope python3 docs/PITFALLS/round-data/R75/test.py                        # rc=2
# 旧证据：R74/test.py 48/0；R8/R9 全绿
python3 docs/PITFALLS/round-data/R74/test.py
python3 docs/PITFALLS/round-data/R8/test.py && python3 docs/PITFALLS/round-data/R9/test.py
```

## 修复
- **A（P2-1）**：`walk.rs:157-159` `is_def = body || defs::is_definition(element) || (element.name == "symbol" && symbol_body_is_verbatim(element))`；无 viewBox symbol 不进 `body_policy` 门控，自身 font-size/继承值与子文本（含嵌套 `<g font-size>`）一致跟随 `policy`（position/xy 24、none 12）；有 viewBox symbol 仍 verbatim 12。`src/transform/tests_r74.rs` 的 `Case` 增 `position` 列（无 viewBox symbol=24），`docs/PITFALLS/round-data/R74/test.py` A 族同步该期望。
- **B（P2-2，选 ②）**：`src/transform/text.rs:195-219` 新增 `scan_verbatim_body_text(element, index, passthroughs)`：对 walk early-return 的 verbatim/定义体（viewBox pattern/marker/symbol、obb mask/clipPath/gradient、strokeWidth 或非法值 marker、position/none 下 user-space 定义体、filter）只扫描子 `<text>/<tspan>` 非有限 `font-size`/`textLength`（属性与 inline style）记录 W7，值原样、不改渲染/字节；`walk.rs` 6 处 early-return 前调用。`ARCHITECTURE/warnings.md:79` W7 行补该口径。
- **C（P3）**：`src/transform/domains.rs:251-421` 新增 5 条 `definition_body_is_verbatim_*` 直接单测（viewBox pattern/symbol/markerUnits 非法值回落、obb mask/clipPath、gradient 默认/filter、非法 viewBox 回落、user-space pattern/marker）；`ARCHITECTURE/layout.md:82` §4 同步 R74 口径（7 标签+symbol、verbatim 12、user-space body_policy、R75 无 viewBox symbol）；`ARCHITECTURE/tag-protocol.md:19` 补 markerUnits 非法值回落、无 viewBox symbol、`<defs>` 外 symbol 按所在位置继承策略；`R74/meta.toml` 追加两条 amendments（A 族 position 24；R19 的 R18 嵌套 2 FAIL 预存环境红）；`R74/test.py` C6 保留字符串匹配（在此写明未改真实解析）。
- **D（计数/旧证据）**：R19 BASELINE 906→919、COUNTS lib 548→558 / selftest 279→282、注释 `R75 加 10 条`；R57/R64b/R67/R70b/R71/R73 计数快照同步 919/558/79/282；R74/test.py D 族同步。
- **测试**：`src/transform/tests_r75.rs` 5 条 lib（无 viewBox symbol position 自身+子 text（继承/自有/嵌套 g）、xy/none 与 viewBox symbol verbatim、verbatim 定义体 W7 六用例、style nan、有限值静默）；`src/transform/domains.rs` 5 条 lib；`tests/selftest/compose/r75.rs` 3 条 selftest；总数 906→919 = 558 lib + 79 main + 282 selftest（只增不减）。
- **证据**：`docs/PITFALLS/round-data/R75/{test.py,meta.toml}`（56 checks，A–D/T + 四列表）；默认 56/0 rc=0、对 `/tmp/r74_before_bin/svg_grid` 47 pass/9 fail rc=1、`SVG_GRID_BIN=/nope` rc=2。

## 四列数值（修复前/修复后/d1render/cairosvg）
- `<symbol>` 无 viewBox 默认继承 `font-size` position（oracle=源图 `transform="scale(2)"`）：before d1 xor (127,255) ink 23 / cairo (184,255) ink 30；after d1 0/0 ink 91 / cairo 0/0 ink 114（oracle ink 91/114，属性 before symbol 12 vs after 24）。
- `<symbol>` 无 viewBox 自有 `font-size="12"` 子 text 与嵌套 `<g font-size="12">` position：before d1 0/0 ink 91 / cairo 0/0 ink 114（属性子 24、symbol 12）；after d1 0/0 ink 91 / cairo 0/0 ink 114（属性 symbol 24、子 24）。
- 有 viewBox `<symbol>` position/none/xy：new/pin 均 symbol fs=12。
- verbatim 定义体 W7：pat_vb(xy)、mask_obb(position)、clip_obb(position)、pat_us_pos(position) before stderr 静默 / after 报 `2 attributes could not be rewritten, kept verbatim: input #0 <text font-size> "nan"; input #0 <text textLength> "inf"` rc=0，值 nan/inf，输出字节与 before 完全相同，d1render 像素 new vs before 0/0（pat_vb ink 5517、mask_obb 0）。

## 变异（实跑红名）
- M1 `walk.rs` 回退 `|| element.name == "symbol"` → `transform::tests_r75::symbol_without_viewbox_scales_own_and_child_font_size_under_position`、`transform::tests_r74::definition_tags_and_symbol_own_font_size_follow_body_policy`、`compose::r75::symbol_without_viewbox_scales_own_and_child_text_like_the_panel` 红。
- M2 `domains.rs` marker 分支改 false → `transform::domains::tests::definition_body_is_verbatim_viewbox_pattern_and_symbol_and_marker_units`、`definition_body_is_verbatim_invalid_view_box_falls_back_to_user_space`、`transform::tests_r73::owner_definition_scales_mask_and_marker_only_for_user_space`、`transform::tests_r74::definition_tags_and_symbol_own_font_size_follow_body_policy` 红。
- M3 `domains.rs` obb mask/clipPath 分支改 false → `definition_body_is_verbatim_obb_mask_and_clip_path_only`、`transform::tests_r74::definition_tags_and_symbol_own_font_size_follow_body_policy` 红。
- M4 `text.rs` `scan_verbatim_body_text` 改空体 → `transform::tests_r75::verbatim_definition_bodies_still_warn_w7_for_non_finite_text_values`、`verbatim_definition_body_style_nan_still_warns_and_stays_verbatim`、`compose::r75::verbatim_definition_body_text_w7_is_reported_and_values_kept` 红。

## 结果
- `cargo test --offline`：558 lib + 79 main + 282 selftest = 919（R74 906，只增不减）；fmt/clippy `-D warnings` 绿。
- doctor：57 pass / 0 fail / 1 skip（matplotlib/mathtext）。
- install：`sha256sum target/release/svg_grid ~/.local/bin/svg_grid` 一致 `58ba440aa513840b2aae107a0f6ddec0b5aaf3b487ac7155c525f0abe6eafba6`。
- 237 corpus convert vs `/tmp/r72_before_bin/svg_grid`：235 字节相同 + 2 双方 rc=1（mathtext 既有），0 diff / 0 mixed。
- 58 fixtures plot-grid：57 输出（mathtext 双方失败），`--plan` 57/57 相同，d1render 57/57 像素 xor 0。
- 旧证据顶层（全量 75 轮）：41 OK / 34 FAIL；R3–R11、R13–R14、R19–R21、R25、R28–R35、R38、R40–R41、R44–R46、R48–R49、R52–R53、R55、R57、R70–R75 全绿；R15–R18、R22–R24、R26、R36–R37、R39、R42–R43、R47、R50–R51、R54、R56、R58–R69 为预存环境红（缺 pre-fix 路径/二进制、mathtext、install.sh --dry-run、工具目录 install.ps1、R22 缺 /tmp/r22*/.commandcode 等），与 R74 已知集合一致。
- 未做项：未改 `PROGRESS.md`/`ARCHITECTURE.md`（Arranger）；`docs/nh-figure` 只读未改；R74/test.py C6 未改真实解析（可选，写明）；未修 R18 install.sh dry-run 等预存环境红（范围外）；filter 子树嵌入 `<text>` 契约仍只登记观察（非阻塞）。
