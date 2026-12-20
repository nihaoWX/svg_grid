# R70：`--plot-margin` 改为画布长宽百分比

- 轮次：R70（用户 2026-12-20 需求；任务书 `/tmp/r70-dispatch.md`）
- 基线：`f4a8181`（R69 之后；R69 修复 commit `893f585`）
- 修复 commit：见账本 `R70.code_after`（本报告随 commit1 提交，commit2 删除）
- 证据：`docs/PITFALLS/round-data/R70/{test.py,meta.toml}`（60 checks，A/B/C/D/T 五族；缺二进制 rc=2）

## 1. 现象

1. **默认单位**：`--plot-margin` 的数值是绝对 pt，默认四边 24；用户规格要求是**画布长宽百分比**，默认四边各 `1.2%`。在 `f4a8181` 上 `plot-grid --width 1200 --plan` 得 `canvas 1200x969.600`、cell `1152x921.600`（左右 24 pt、上下 24 pt）；正确应为 `canvas 1200x960`、cell `1171.2x936.96`。
2. **1/4 值与轴**：`--width 1000 --height 800 --plot-margin 10,20,30,40` 旧实现得 cell `940x760`（left 40）；按百分比应为 left 400 / right 200 / top 80 / bottom 240 ⇒ cell `400x480`。
3. **缺省 height 不联立**：省略 `--height` 时旧实现只把 margin 常数加进高，不满足 `H = (row_gaps + Σh)/(1 − top% − bottom%)`。
4. **裸 flag**：`--plot-margin` 无值（或后跟 `--width`）报 `missing value for --plot-margin`（rc=2）；规格要求按默认且“同省略”（仍自动留字母带）。
5. **校验 fail-open**：`--plot-margin 100`、`50`、`60,0,60,0`、`0,50,0,50` 等在百分比语义下左右或上下和 ≥100% 仍成功（旧实现当绝对 pt）；
   `--plot-margin 1.2%` 只报 `must be a number`，未点名 `%` 是用法错。
6. **字母带**：`--labels` 且未显式给 margin 时，旧 `execute.rs:62-68` 用 `plot_margin.top = max(top, band)` 把绝对 pt band 直接与绝对值取 max。百分比语义下 `top` 是 H 的比例，需与 H 联立。
7. **doctor**：`DEFAULT_MARGIN = 24.0`、`size + 2*24` 且不传 `--plot-margin`；默认改 1.2% 后 `sx=sy=1` 假设失效；`help` 写 `canvas = panel + the default --plot-margin`。
8. **措辞/文档**：`warnings/labels.rs` 旧句 `top >= label size`；`help.rs` 写 `default 24`；`ARCHITECTURE/layout.md`、`cli.md`、`warnings.md` 与指南 `02a`（21568 B >20000 B，且写默认 24）仍是绝对 pt。只读 `docs/nh-figure/references/assembly.md:23` 仍写 `default four sides 24`（不改，登记）。

## 2. 复现步骤

```bash
cd <repo>
# 修前（f4a8181 的 /tmp/r70_before_bin）
/tmp/r70_before_bin plot-grid --input panel.svg --width 1200 --plan
#   canvas 1200x969.600 / cell 1152x921.600        （24 pt）
/tmp/r70_before_bin plot-grid --input panel.svg --width 1000 --height 800 \
  --plot-margin 10,20,30,40 --plan                   # cell 940x760（绝对 40/20/10/30）
/tmp/r70_before_bin plot-grid --input panel.svg --width 1200 --plot-margin
#   svg_grid: missing value for --plot-margin ... rc=2
/tmp/r70_before_bin plot-grid --input panel.svg --width 1000 --plot-margin 1.2%
#   svg_grid: --plot-margin must be a number, got "1.2%" ...
# 修后
./target/release/svg_grid plot-grid --input panel.svg --width 1200 --plan
#   canvas 1200x960 / cell 1171.200x936.960
./target/release/svg_grid plot-grid --input panel.svg --width 1000 \
  --height 800 --plot-margin 10,20,30,40 --plan       # canvas 1000x800 cell 400x480
./target/release/svg_grid plot-grid --input panel.svg --width 1200 --plot-margin --plan
#   canvas 1200x960（与省略相同）
./target/release/svg_grid plot-grid --input panel.svg --output /tmp/o.svg --plot-margin 100
#   svg_grid: invalid input: --plot-margin left + right = 200.0000% of the canvas width leaves no drawable grid area  rc=2
```

## 3. 规格与裁决（写入 `ARCHITECTURE/cli.md` / `layout.md` / `--help`）

- **单位**：`--plot-margin` 数值是**百分数**（`1.2` = 1.2% = 0.012）；左右边 = `W × p/100`，上下边 = `H × p/100`。给 1 个值 = 四边同百分比；给 4 个值 = `top,right,bottom,left` 各按对应轴；`0` 仍为 0；裸 flag（无值或后跟 flag，不吞 `--width`）=默认且视为未显式给；`%` 后缀是 usage 错（点名 flag+值）。累积天然成立：一次组图留下的留白已是输入图的一部分，外层按最终画布再加（2 层 1.2%+1.2% 断言）。
- **缺省 height 联立**：`H = (row_gaps + Σh) / (1 − top% − bottom%)`；显式 `--height` 直接用给定 H（上下边按给定 H 的百分比，不联立）。宽度同理 `available_w = W(1 − left − right) − gap·(cols−1)`。
- **自动字母带联立**：未显式给 margin 且有字母时 `band = auto_label_top_band(size, vjust)`（绝对 pt，随画布宽缩放），`top_abs = max(top%·H, band)`；不足时 `H` 重解为 `(row_span + band)/(1 − bottom%)`（等价 `top% = max(1.2%, band/H)`）；显式给 margin 时尊重百分比（`top_abs = max(pct_top·H, band)`，不够则 W5 告警/内移）；`--plan` 与真跑共用同一 `compute_grid`，plan 行格式不变。
- **fail-closed**：四值非负/有限；`left+right ≥ 100%`、`top+bottom ≥ 100%`（无/有 height 均拒）、`available_w/h ≤ 0`（含 gap）由 `compute_grid` 返回 `InvalidInput`，英文一句点名 `--plot-margin`+百分比值，rc=2、不写产物；`60,50,0,0` 跨轴合法。
- **doctor**：stage 2 显式 `--plot-margin 0` 且画布 = 面板自然尺寸，保持 `s=1`（不再依赖 24 pt 与取整）。
- **W5 措辞**：`omit --plot-margin (default 1.2%) to reserve the band, or enlarge top %` / `enlarge --plot-margin top (percent of height)`；`NOTE_LABEL_CLIP` 写 `a small --plot-margin moves its baseline inward; omit it to reserve a band.`

## 4. 修法

### 4.1 代码

- **`src/layout.rs`**：`Margins`（:21）四字段改存轴比例并写明 rustdoc（`0.012`=1.2%）；`DEFAULT_MARGIN_PERCENT = 1.2`（:33）；新增 `percent()`（:56，`p/100`）、`default_percent()`（:61）；`uniform()` 改为比例语义、`zero()` 保持；无绝对 pt 兼容窗。`GridSpec` 新增 `auto_label_top: Option<f32>`（:82）。`compute_grid`（:103）：非负/有限（:158-175），`left+right>=1.0` fail-closed（:176-181），`available_w = W*(1-left-right)-gaps` 且 `<=0` 拒（:182-185，文案点名 `--gap` 与 `--plot-margin`）；`top+bottom>=1.0` 拒（:232-243），`row_span = row_gaps+sum_h`（:244），无 height 时 `percent_h = row_span/(1-top-bottom)`（:248），`auto_label_top=Some(band)` 且 `top*percent_h < band` 时 `(row_span+band)/(1-bottom)`（:249-252），显式 height 用给定值（:245）；`top_abs = max(top*H, band)`（:258-261）；`available_h`（:262）与 `<=0` 拒（:263-268）。`--plan` 与真跑共用。
- **`src/cli/parse.rs`**：辅助函数搬到 `src/cli/args_helpers.rs`（3319 B；`canonical/is_flag_like/take_value/parse_f32/parse_f64/non_negative/count/parse_f32_list`），parse.rs 19897→18746 B（≤20000）。`PlotGridArgs` 默认 `Margins::default_percent()`（:153）；`--plot-margin` 可选值分支（:246-265）：下一 token 不是 flag-like 才解析并 `given=true`，否则默认且 `given=false`；`parse_margins`（:437-465）：`%`/负值/个数错点名 flag+值/规则，正常存 `percent()` 或四值 `/100`。
- **`src/cli/arg_helpers`/调用点**：`doctor/args.rs:8`、`style.rs` 改用 `args_helpers`；`execute.rs:62-69` 不再把 band 预先 max 进 `plot_margin.top`，改为计算 `auto_label_top = (!plot_margin_given && wants_letters).then(...)`（:68-69），放进 `GridRequest{ margin, auto_label_top }`（:82），真跑 `PlotGridSpec` 透传（:145）；`src/plan.rs:58` `GridRequest.auto_label_top` 与 `prepare` 构造 `GridSpec`（:225）；`src/lib.rs:76` `PlotGridSpec.auto_label_top` 与内部 `GridRequest` 透传（:190）；`src/cli.rs` 新增 `mod args_helpers;`、`#[cfg(test)] mod margin_tests;`。
- **`src/cli/doctor/`**：`run.rs:243` `(width,height)=(size.width,size.height)`、`:260-261` 传 `--plot-margin 0`；`DEFAULT_MARGIN` 删除（`doctor/mod.rs:49-53` 注释改说明）；`natural.rs:4`、`help.rs:142` 文案同步。
- **告警**：`src/warnings/labels.rs:45-56` `describe_moved_label`、`:116-148 describe_clipped_label` 的 Fix 改百分比措辞；`src/warnings/mod.rs:75` 缩放说明 `1.2%` 与 `2.4%` 数值、`:158-160 NOTE_LABEL_CLIP`。
- **测试**：新增 `src/cli/margin_tests.rs` 4 条（百分比存轴比例、裸 flag 默认且 not given、% 后缀 usage 错、坏列表）；`src/layout_tests.rs` +10 条（343/398/431/492：各轴百分比、四值各轴、字母带联立解 H、无面积 fail-closed）；`tests/selftest/compose/r70.rs` 6 条 e2e（plan+SVG 默认 1.2%、1/4 值、裸 flag 保字母带、嵌套累积、0 margin、极端值 rc=2）；`tests/selftest/compose/mod.rs` 挂 mod。旧非零 margin 测试换算：`transform/mod.rs:70-95,130-151`（120×90 的 5/10 → `5/90.0,10/120.0`）、`labels/mod.rs:94-96`（H=800 top40 → `0.05`）、`labels/mod.rs:213-279`（`--plot-margin 1` 1% 仍触发 W5）、`compose/plot_grid.rs:357`（200×160 的 20/30/40/10 → `0.125,0.15,0.25,0.05`）、`cli/tests.rs:43-44,143-151,226-236,284,293`（1,2,3,4 → 0.01..0.04 等）；所有 `PlotGridSpec/GridRequest/GridSpec` 字面量补 `auto_label_top: None`（64 处，字节约束见 §5）。测试 840→854 = 511 lib + 77 main + 266 selftest。

### 4.2 文档/帮助

- `help.rs:52-62`：百分比语义、默认 1.2、1/4 值顺序、累积、裸 flag（仍算未显式给）、`0`、`%` usage 错、缺省 height 联立公式；`help.rs:142` doctor 改自然尺寸+`--plot-margin 0`。
- `ARCHITECTURE/layout.md:17-20,38-39`：百分比定义、累积、字母带联立、`available_w/h` 公式、默认 1.2%；
- `ARCHITECTURE/cli.md`：`--plot-margin` 契约（含裸 flag/错误/fail-closed）与 doctor 句（:109）；
- `ARCHITECTURE/warnings.md:63`：外层漏 `--plot-margin 0` 的缩放偏差 `0.976`（约 2.4%）；
- 指南：`02a_svg_grid_assembly.md` 更新边距/字母空间/行调用示例等 PASS 文本，压缩 21568→19972 B（≤20000 B）；`01_canvas_layout.md`、`05_checklist.md` 同步；镜像 `tools/manuscripts_skills/general-figure-guide` 已同步但未 commit 主仓（留给 lead）。
- 只读未改：`ARCHITECTURE.md:44`、`PROGRESS.md`、`INSTRUCTIONS.md`、`docs/nh-figure/**`（`references/assembly.md:23` 仍写默认 24，登记给 lead）；`ARCHITECTURE/testing.md` 计数 789 为预存旧数。

## 5. 证据与测定

- **三模式**：默认（新二进制）60 passed / 0 failed rc=0；`SVG_GRID_PIN_BIN=/tmp/r70_before_bin` 27 passed / 33 failed rc=1；`SVG_GRID_BIN=/nope` rc=2（`missing SVG_GRID_BIN: /nope`）。A 族 `--plan`+SVG 双 oracle（默认 1200×960/1171.2×936.96/圆 131.52,245.76；10% 960×768/216,288；四值 400×480/440,200；2 行 gap40 H≈1960.984；显式 400×360；裸=省略且不吞 --width；字母带 H≈969.595/cy 255.24/y16；显式 1.2 抑制带；0 保持 200×160；嵌套 2400×1920/285.527,502.763）；B 族 d1render 像素：默认中心≈(131,245)、10%≈(216,288)、裸=省略 xor 0、嵌套≈(285.5,502.8)、字母带 bbox (14..134,4..258) vs 显式 0 (0..122,1..242)；C 族 13 条 fail-closed；D 族 doctor 57/0/1、逐 fixture verdict/codes/problems 与 base 一致、仅 ms/svg/png 字节与 5 个 ink_pixels 差；T 族 7 条对 base 红（缺省 24 pt、绝对 4 值、裸 flag missing、无 percent 校验、1.2% 报 number、doctor +48 画布、JSON 差异）。
- **doctor --json 逐条解释**：新 vs base 均 57/0/1；`status/step/warning_codes/problems/why/stderr` 完全一致；仅 `ms`（47）、`svg_bytes`/`png_bytes`（57）与 `ink_pixels`（5）不同。5 个 ink 差：annotate 4116→4115、lines_linetypes 5071→5070、segments 7076→7075、smooth_ribbon 9474→9473（−1，画布少 48 pt 后抗锯齿边缘 1 像素）、matplotlib/subplots_gridspec 3205→3219（+14，字形/线条落在不同亚像素，verdict 不变）。svg_bytes 57 个变小（例 annotate 12046→12007、area_ribbon 14222→14042、bars_dodged 8964→8933），因画布去掉 48 pt；png_bytes 同步变小（例 5986→5609、13256→12769、4403→4095）；mathtext 跳过不变。
- **语料差异归因**：`git ls-files 'tests/**/*.svg'` 231 个：`convert --check` 全部输出/rc 与 base 一致（0 差），`convert --output` 231/231 字节 0 差。`tests/fixtures/**/*.svg` 58 个：`plot-grid --width 600 --ncol 1` 默认 57 ok + mathtext 两边 rc=2；57 个输出全部不同（预期）：canvas 旧 600×416 → 新 600×400（H −16），cell 旧 552×441.6 → 新 518.4×403.2（ΔW −33.6、ΔH −22.4，s 旧 5.52 vs 新 5.184）；`--plan` 同样 58/58 差（canvas/cell）；`--plot-margin 0` 时 57/57 字节 0 差（仅 mathtext 两边相同 rc=2；这是唯一差异输出，脚本记为 rc 2/2 一行，归因为双向同错，不是 margin 变更）。未对 `--labels` 自动 band 做全语料对比（单测+selftest+e2e 覆盖）。
- **变异（5 条实跑全红名）**：
  1. 默认 `DEFAULT_MARGIN_PERCENT 1.2→24` ⇒ 10 red：A1、A2、A7、A11b、A12、A12b、A15、B1、B4、B5。
  2. H 不联立（直接 `row_span`）⇒ 14 red：A1、A2、A3、A4、A7、A11b、A12、A12b、A13、A15、B1、B2、B3、B5。
  3. 百分比当绝对值（`uniform(*all)`/不除 100）⇒ 15 red：A3-A6、A8、A13、B2、C1×6、C2×3。
  4. 删 `top+bottom>=100%` 除零守卫 ⇒ 2 red：C1 `60,0,60,0`、C1 `top_bottom_100_auto`。（注：单删 `left+right>=100%` 守卫仍被既有 `available_w<=0` 挡住 ⇒ 0 red，故换成真正去除除零守卫，这是对原派单第 5 条变异的合理替换。）
  5. 裸 flag 回到 `missing value` ⇒ 5 red：A9、A10、A11、A11b、B3。
- **门禁**：`cargo test --offline` 511+77+266 全绿（854）；`cargo fmt --all --check` 通过；`cargo clippy --offline --all-targets -- -D warnings` 通过；源码/测试/脚本文本 ≤20000 B（新/改文件：parse.rs 18746、cli/tests.rs 19983、lib.rs 19285、plan.rs 18508、args_helpers.rs 3319、margin_tests.rs 4195、transform/tests 等）；文档 ≤20000 B（ARCHITECTURE 15233/15944/11077，02a 19972）；指南两副本 `diff -rq` 空。
- **安装**：`./install.sh` 因网络 raw GitHub 404 失败（安装前 `~/.local/bin/svg_grid` 为 base sha `00e01b9e...`）；随后 `bash scripts/install-from-source.sh` rc=0 完成编译/二进制/语料(58 fixtures)/字体(8)/默认风格同步，装后 `sha256sum target/release/svg_grid ~/.local/bin/svg_grid` 均为 `f889caa4...f7ce652ca`，装后 `svg_grid doctor` = 57 pass/0 fail/1 skip。基线 sha `/tmp/r70_before_bin` = `00e01b9e...df5cb`。
- **旧证据**：`run_old_evidence.sh` 本轮（含 R70 已跑）31/69 绿；base 同口径 26/68 绿（R3/R10/R11/R48 因副本/flaky 红，本轮绿）。预存红（与 base 相同）：R8/R9（traced.rs 49915 B >20000）、R13/R14/R16/R17/R18/R19/R20/R21/R24/R26（嵌套 R8/R9/R15 链）、R15、R22、R23、R36、R37/R39/R42/R43/R47/R50-R56/R58-R62/R64-R66；R57/R67 单独 rc=0。旧证据修改：R13/R25/R32/R38 绝对→百分比等价或基线 hash；R63/R67 plot-grid 加显式 `--plot-margin 0`；R19/R57/R64b/R67 计数 854/511/77/266。

## 6. 偏离与遗留（需 lead / 用户知悉）

1. **`./install.sh` 无法离线/联网校验**：本机 raw.githubusercontent 404，导致网络安装器退回 `scripts/install-from-source.sh`；`install.sh` 本身未改，不受 R70 影响。
2. **只读文档未改**：`ARCHITECTURE.md:44` 仍可能写默认 24、`docs/nh-figure/references/assembly.md:23` 明确写 `default four sides 24`（旧文案，留 lead），`ARCHITECTURE/testing.md` 计数 789 旧数；`PROGRESS.md` R70 行已由 lead 预置。
3. **`--height` 显式下字母带规则**：按派单建议 `top_abs = max(top%·H, band)`（显式 1.2% + 小 H 时字母带会顶高 top 并可能使 `available_h` 变负 fail-closed）；`plan` 与真跑一致；未改 plan 行格式。
4. **语义裁决**：无绝对 pt 兼容窗（用户规格要求整体换单位）；`Margins::uniform` 从“值”变“比例”；旧测试中 `--plot-margin 1`（labels 用例）在 1% 下仍触发 W5，断言无损；`--plot-margin 60,50,0,0` 跨轴合法已在证据 C4。
5. **预存红**：R8/R9 因 `src/convert/traced.rs 49915 B` 超 20 KB，未在本轮修（范围外，留后续轮）；旧证据 R14 等在 base 同样红。
6. **指南压缩**：`02a` 为压到 ≤20000 B 合并改写若干重复段落（内容保留关键口径，两副本一致）；镜像副本未在 svg_grid 仓提交（留给 lead 的主仓）。
7. **变异 M4 替换**：纯删 `left+right>=100%` 守卫不红（被 `available_w<=0` 冗余兜住），改为删 `top+bottom>=100%` 除零守卫（红 2 条），已在 §5 说明。
