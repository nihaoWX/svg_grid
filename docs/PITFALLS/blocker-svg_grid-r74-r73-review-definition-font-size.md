# [pitfall:blocker] R74：R73 评审 P2-1/P2-2/P3 修复（DEFINITION_TAGS 全集与 symbol、verbatim 定义体字号、W7 口径、前导零 grid id、R73 meta 更正）

- 仓库：`/home/nihao/bioagentforge/tools/svg_grid`
- 基线：`2e9a0de`（R73 收口 + PROGRESS 更新）；修复 commit 见账本 R74 `code_after`
- 报告：issue #13

## 现象
1. **P2-1（定义元素自身字号漏标签）**：`src/transform/walk.rs:159-168` 的 `is_def` 只匹配 `mask|clipPath|pattern|marker`，`src/transform/defs.rs:45-53` `DEFINITION_TAGS` 有 7 个（多 `filter`、`linearGradient`、`radialGradient`），另有 `<symbol>`。`<filter>`/`<radialGradient>`/`<symbol>` 自身 `font-size="12"` 在 `position` 下被缩成 24；`<pattern viewBox>`/`<marker viewBox>`/`<symbol viewBox>` 在 `xy` 下被缩成 24，而 renderer 已按 viewBox/objectBoundingBox/markerUnits 映射定义体，d1render 可见差（5502/428/1660/13 px）。
2. **P2-2（W7 口径写窄）**：`ARCHITECTURE/warnings.md:79` 只写「`<g font-size="nan">` 在缩放策略下报 W7」，实测非 text 元素继承 `font-size="nan"` 在 `position`/`none` 也报，且属性与 inline style 两条路径都报。
3. **P3-A（前导零 grid id）**：`src/groups.rs:18-25` 接受 `svg_grid-panel01`/`svg_grid-panel0`/`svg_grid-cell00` 为组合图 wrapper；按 1-based 语义应收紧为 `[1-9][0-9]*`，命名空间形 `X-svg_grid-labels3` 通过 `rsplit_once("-svg_grid-")` 有意保留。
4. **P3-B（R73 口径与证据）**：`docs/PITFALLS/round-data/R73/meta.toml` 把 `tests_r73.rs` 8 条写成全部（实际 +9 lib = tests_r73.rs 8 + `src/groups.rs` 1）；touched R70b 的「R73 +12 注释」不存在（实际是 `R73 加 9 条`）；R73/test.py 的计数快照需同步 906/548/79/279。

## 复现步骤
```bash
cd /home/nihao/bioagentforge/tools/svg_grid
python3 docs/PITFALLS/round-data/R74/test.py                                  # 48 pass / 0 fail rc=0
SVG_GRID_BIN=/tmp/r73_pin_bin/svg_grid python3 docs/PITFALLS/round-data/R74/test.py  # 有牙 24/24 fail rc=1
SVG_GRID_BIN=/nope python3 docs/PITFALLS/round-data/R74/test.py               # 缺二进制 rc=2
python3 docs/PITFALLS/round-data/R73/test.py                                  # 58 pass / 0 fail rc=0
python3 docs/PITFALLS/round-data/R8/test.py                                   # 全绿
python3 docs/PITFALLS/round-data/R9/test.py                                   # 全绿
```

## 修复
- P2-1：`walk.rs` 改为 `let is_def = body || defs::is_definition(element) || element.name == "symbol";`，并新增 `domains.rs:157-187` `definition_body_is_verbatim`（`body_is_verbatim` + obb mask/clipPath + `markerUnits != userSpaceOnUse` marker）；`text_policy` 对 verbatim 定义体强制 `ScalePolicy::None`（任何策略含 xy 保持 12），其余定义体走 `body_policy`（user-space `xy` 24，`position`/`none` 12），不门控 `in_defs`（`<defs><g><text>` 经 `<use>` position 仍 24）。
- P2-2：`ARCHITECTURE/warnings.md:79` W7 行改为「任何策略下（含 position/none），属性与 inline style 两路径」，测试钉住；`ARCHITECTURE/tag-protocol.md` 登记定义体/verbatim 口径与前导零 wrapper 语法。
- P3-A：`groups.rs` `is_grid_suffix` 的数字首字节 `1..=9` 且余下全 ASCII 数字；补 `svg_grid-panel01`/`panel0`/`cell00` 与命名空间形测试。
- P3-B：R73/meta.toml 追加 amendments（+9 lib 与 R70b 真实改动）；R73/test.py 无四标签 is_def 残留断言并同步 906/548/79/279；R19/R57/R64b/R67/R70b/R71/R73 计数快照同步。
- 测试：`src/transform/tests_r74.rs` 5 条 lib（16 标签/symbol 用例表 × attr/style × position/none/xy + verbatim xy + defs g + W7 两策略两路径 + rect style nan position/none）；`tests/selftest/compose/r74.rs` 4 条；`src/groups.rs` 1 条；总数 906 = 548 lib + 79 main + 279 selftest。
- 证据：`docs/PITFALLS/round-data/R74/{test.py,meta.toml}`（48 checks，A–D/T）；默认 48/0 rc=0、对 `/tmp/r73_pin_bin/svg_grid` 24 pass/24 fail rc=1、`SVG_GRID_BIN=/nope` rc=2。

## 四列数值（修复前/修复后/d1render oracle/cairosvg oracle）
- pattern viewBox xy：new fs12 ink5517 vs oracle12 (0,0)，vs oracle24 (5502,255)；base 同 new (0,0)；pin fs24 vs oracle12 (5502,255)。cairosvg oracle 按 R73 记录（visible mask 场景 0/0，pin (428,204)）。
- marker viewBox xy：new fs12 ink651 vs oracle12 (0,0)，vs oracle24 (428,255)；marker strokeWidth xy：new fs12 ink918 vs oracle12 (0,0)，vs oracle24 (577,255)；symbol viewBox xy：new fs12 ink1360 vs oracle12 (0,0)，vs oracle24 (1660,255)。
- obb mask xy：new fs12 ink30009 oracle (0,0)，pin fs24 差 (13,204)；obb clipPath xy：new fs12 ink32000 oracle (0,0)；filter position：new fs12 渲染同 oracle (0,0)；symbol 无 viewBox xy：new fs24 ink91 oracle (0,0)（base fs12 差 127,255）。

## 变异（实跑红名）
- M1 walk.rs `is_def` 回退 4 标签 → `transform::tests_r74::definition_tags_and_symbol_own_font_size_follow_body_policy`、`compose::r74::definition_tags_own_font_size_attr_and_style_follow_body_policy` 红。
- M2 defs.rs `DEFINITION_TAGS` 去 `filter`（数组降为 6）→ 同上两项红。
- M3 walk.rs `is_def` 去 `symbol` → 同上两项红。
- M4 groups.rs 回退数字检查（`!digits.is_empty() && all digit`）→ `groups::r74_tests::leading_zero_grid_ids_are_not_wrappers`、`compose::r74::leading_zero_grid_ids_are_not_reused_as_wrappers` 红。
- M5 domains.rs 禁用 `body_is_verbatim` → `transform::tests_r74::verbatim_bodies_keep_own_font_size_under_x_and_y_too`、`transform::tests_r74::definition_tags_and_symbol_own_font_size_follow_body_policy`、`compose::r74::verbatim_body_own_font_size_stays_12_under_xy`、`compose::r74::definition_tags_own_font_size_attr_and_style_follow_body_policy` 红。

## 结果
- `cargo test --offline`：548 lib + 79 main + 279 selftest = 906（R73 896，只增不减）；fmt/clippy `-D warnings` 绿。
- doctor：57 pass / 0 fail / 1 skip（matplotlib/mathtext）。
- install：`sha256sum target/release/svg_grid ~/.local/bin/svg_grid` 一致 `5896f198c91b8c5c698bdbd112532f064efc56b5762f391911602400badd43ed`。
- 237 corpus convert vs `/tmp/r72_before_bin/svg_grid`：235 字节相同 + 2 双方 rc=1（mathtext 原有），0 diff / 0 mixed。
- 58 fixtures plot-grid：57 输出（mathtext 双方失败），`--plan` 57/57 相同，d1render 57/57 像素相同。
- 旧证据主树：40/74 绿（R70/R71/R72/R73/R74、R19、R8/R9/R14 全绿；R62b/R64b/R66b/R70b MISSING 为 runner 既有；其余红为环境缺 pre-fix 二进制或 install/skill 预存红）。
- 未做项：未改 `PROGRESS.md`/`ARCHITECTURE.md`（Arranger）；`docs/nh-figure` 只读未改；未修 R18 install.sh dry-run 等预存环境红（范围外）。
