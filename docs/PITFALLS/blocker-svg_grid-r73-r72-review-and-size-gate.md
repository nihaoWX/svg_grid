# [pitfall:blocker] R73：R72 评审 P1-1/P2-1/P3 修复与 20000B 体积门禁（src/convert/traced.rs 拆分）

- 仓库：`/home/nihao/bioagentforge/tools/svg_grid`
- 基线：`1bad1fa`（R72 收口后）；修复 commit 见账本 R73 `code_after`

## 现象
1. **P1-1（渲染 bug）**：`src/transform/walk.rs:152-156` 的 `text_policy` 仅在进入定义元素**孩子**后走 `body_policy`；访问 `<mask>/<clipPath>/<pattern>/<marker>` 元素本身时 `body=false`，其自身继承 `font-size="12"`（及 inline style）在 `position`/`none` 宿主下被缩放（s=2 时 12→24；非等比 300×160 会变成 `29.394`），d1render 可见差异。
2. **P2-1（告警回归）**：定义体 `<text>/<tspan>` 非有限 `font-size="nan"`/`textLength="inf"` 在 `position`/`none` 下因 `text_policy` 为 `None` 被整体跳过，丢 W7；base 打印 `2 attributes could not be rewritten, kept verbatim`，pin 静默。反向 `<g font-size="nan">` 在 xy 下 pin 新告警/base 静默。
3. **P3-1**：`src/groups.rs:13-30` `is_grid_id` 用 `starts_with("svg_grid-")`/`contains("-svg_grid-panel")`，普通 id `foo-svg_grid-cell`/`my-svg_grid-panel`/`svg_grid-decor` 被误判为产物，跳过 wrapper 并污染命名空间。
4. **P3-2**：`docs/PITFALLS/round-data/R72/test.py` 有 `or True`、`lines[0] == lines[0]` 永真断言与 `for ...: pass` 死循环。
5. **P3-3/P3-4**：`R72/meta.toml` note 的 `273 corpus convert` 实为 237；`R71/meta.toml` 未实际更正；`R70/test.py` D5 `grown == 56` 少算 1（实际 57/57）。
6. **P3-5**：`src/serialize.rs` 非 inline 元素纯空白文本孩子折叠成 `<name/>` 丢空白节点（低优先，已登记 Known Issues）。
7. **门禁（D）**：`src/convert/traced.rs` 50073 B > 20000 B，R8/R9 唯一预存失败项。

## 复现步骤
```bash
cd /home/nihao/bioagentforge/tools/svg_grid
python3 docs/PITFALLS/round-data/R73/test.py                       # 58 pass / 0 fail rc=0
SVG_GRID_BIN=/tmp/r73_pin_bin/svg_grid python3 docs/PITFALLS/round-data/R73/test.py  # 有牙 rc=1
SVG_GRID_BIN=/nope python3 docs/PITFALLS/round-data/R73/test.py    # 缺二进制 rc=2
python3 docs/PITFALLS/round-data/R8/test.py                        # 全绿（traced 拆分后）
python3 docs/PITFALLS/round-data/R70/test.py                       # 67 pass / 0 fail（D5=57）
```

## 修复
- P1-1：`walk.rs` 改为 `let is_def = body || matches!(element.name.as_str(), "mask"|"clipPath"|"pattern"|"marker"); let text_policy = if is_def { body_policy(policy).unwrap_or(ScalePolicy::None) } else { policy };`，**不**门控 `in_defs`（`<defs><g><text>` 经 `<use>` position 仍缩 24）。
- P2-1：`factor=None` 仍扫描并记录 W7 不改值：`text.rs` `rewrite_style_font_size` `None` 分支调用 `style::scan_font_length_report`；`rewrite_text_attr` 的非有限分支本已扫描；`<g font-size="nan">` 显式登记为有意新增 W7 并测试。
- P3-1：`groups.rs` `is_grid_suffix`/`is_grid_id` 改为锚定 `^svg_grid-(panel|cell|labels)\d+$` 与末尾 `-svg_grid-(panel|cell|labels)\d+$` 纯字符串解析（无 regex 依赖），补误判 id/精确 id 测试。
- P3-2：R72/test.py 去永真断言：E1 检查 `rstrip`/根行/尾行，E3 检查每个 wrapper 单独成行且缩进，G2 检查真实旧短语；删死循环。
- P3-3/P3-4：R72/R71/R70 meta 追加 amendments（只增不改）；R70 D5 改为对 pre-R72 base 计数 `grown == 57`（对 pre-R70 base 为 56，保留有牙）；R19/R57/R64b/R67/R70b/R71 计数快照更新 896/542/79/275。R32/R29/R30/R71 语义断言保留（仍可失败，报告确认）。
- P3-5：`ARCHITECTURE/tag-protocol.md` 登记 Known Issues（不改 serialize）；`ARCHITECTURE/warnings.md` W7 行补 R73 定义体/`<g font-size=nan>` 口径。
- D：`src/convert/traced.rs` 拆为 `src/convert/traced/{mod,detect,fingerprint,font,helpers,prefilter,report,tests}.rs`（最大 10244 B ≤20000），`mod` 声明（无 `include!`），公开 API `detect_source`/`render`/`TracedReport` 不变，测试断言不变；`tests/selftest/compose/r73.rs` 与 `src/transform/tests_r73.rs` 新增。
- 文档：`docs/`/`ARCHITECTURE/` 无旧 `--plot-margin 24`；仅 `tests/user_tests/2026-12-19/README.md` 为用户只读文件不改；指南两副本 `diff -rq` 空。

## 四列数值（修复前/修复后/d1render oracle/cairosvg oracle）
- P1-1 mask 可见场景（100×80→400×320 s=4, position）：new vs oracle d1render xor `(0,0)`、cairosvg `(0,0)`；pin（R72）d1render `(428,204)`；base（pre-R72）`(0,0)`。
- P2-1：new 在 position/none 打印 `2 attributes could not be rewritten, kept verbatim`（值 nan/inf 原样）；pin stderr 空；base 与 new 相同。
- 其它定义元素 attr/style：position/none 保持 12、xy 24（clipPath/pattern/marker/mask）。

## 变异（实跑红名）
- M1 `walk.rs` `is_def = body`（去掉定义元素匹配）⇒ `tests_r73::definition_own_font_size_is_verbatim_under_position_and_none`、`sense_check_position_body_text_inherits_definition_font_size_without_doubling` 红（+ compose/r73 同类）。
- M2 `text.rs` `None => (None, Vec::new())`（去掉 W7 扫描）⇒ `tests_r73::non_finite_style_font_size_on_definition_body_warns_under_position` 红。
- M3 `groups.rs` 回退旧 `starts_with/contains` ⇒ `groups::tests::grid_ids_are_exact_wrappers_only` 红。
- M4 `walk.rs` `is_def = body || in_defs` ⇒ `tests_r73::defs_g_via_use_still_scales_under_position` 红。

## 结果
- `cargo test --offline`：542 lib + 79 main + 275 selftest = 896（R72 883，只增不减）；fmt/clippy `-D warnings` 绿。
- doctor：57 pass / 0 fail / 1 skip。
- install：`sha256sum target/release/svg_grid ~/.local/bin/svg_grid` 一致 `8833dff3…`。
- R8/R9：全绿（R8 223 文件全部 ≤20000 B，无 `include!`）。
- 237 `tests/**/*.svg` convert：235 字节相同 + 2 双方 rc=1（mathtext 原有），0 diff / 0 mixed。
- 58 fixtures plot-grid：57 输出（mathtext 双方失败），`--plan` 57/57 相同，d1render 57/57 像素相同。
- 旧证据顶层：R19 仅 R18（install dry-run 预存/环境）红；其余在跑/预存红集合不变（详见 R73/meta.toml note）。
- 未做项：未改 `PROGRESS.md`/`ARCHITECTURE.md`（Arranger）；`docs/nh-figure` 只读未改；P3-5 仅登记 Known Issues 未改 serialize；未修 R18 install.sh dry-run 预存/环境红（非本轮范围）。
