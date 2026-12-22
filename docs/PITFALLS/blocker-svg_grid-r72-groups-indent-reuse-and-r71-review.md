## 现象

在 `2c105f4`（R71 后）构建的二进制上运行 `svg_grid plot-grid`：

1. **输出缺少三种 `<g>` 分组**：每个真实输入面板没有 `<g id="svg_grid-panelN">` 外层，`--labels` 产生的 `<text>` 没有 `<g id="svg_grid-labelsN">`，网格格位没有 `<g id="svg_grid-cellN">` 外层（只有内层 `data-svg-grid-cell` 与 `data-scale`）。`INSTRUCTIONS.md`「svg_grid输出的svg内部结构」要求三组 `<g>`，N 从 1 起：panel 按真实面板顺序（空垫片不编号）、labels 按产生顺序（`""` 空项不编号）、cell 按网格格位顺序（空垫片也占号）。
2. **组合图复用识别缺失**：把上一轮 `plot-grid` 产物作为输入再 `plot-grid`，会被再包一层 `data-svg-grid-cell`（输出里 `data-svg-grid-cell="0"` 出现 2 次）；要求输入含 `svg_grid-` 前缀 id 的 panel/cell `<g>` 时直接复用、不再重复包，且全文档 id 唯一。
3. **XML 无缩进**：`plot-grid` 输出是单行压缩 XML，`<g>` 不各自成行；要求 `dom::serialize` 输出两空格缩进换行，文本节点不得引入影响渲染的空白（`<text>`/`<tspan>` 保持行内），`--output-svgz` 同一序列化。
4. **定义体文本在 `position`/`none` 宿主下被缩放**：`<mask>`/`<clipPath>`（user-space 定义体）body 内 `<text font-size="12">` 在 `data-scale="position"` 面板里被改成 24，而 pattern body 保持 12；`ARCHITECTURE/tag-protocol.md:21-22` 与 `src/transform/walk.rs:146-147` 声称 `position`/`none` 定义体原样。要求定义体内 `<text>`/`<tspan>` 的 `font-size`/`textLength` 走同一 `body_policy` 门控（`xy`/`x`/`y` 缩、`position`/`none` 原样），定义体坐标重映射保持 R58 现状。
5. **绝对单位 `pt`/`pc`/`cm`/`mm`/`in` 不缩放**：`font-size="12pt"` 在 `position` 面板保持 12pt；d1render oracle（`<g transform="scale(2 2)">` 同源）diff 0/0 要求 24pt（数值×因子、后缀保留），相对单位 `em`/`%`/`rem` 仍原样。
6. **`style` 前导 CSS 注释挡住 `font-size` 重写**：`style="/* note */ font-size: 12px; fill: red"` 输出仍为 `font-size: 12px`；要求跳过前导 `/* … */` 注释并保留，其余声明不破坏。
7. **继承 `<g font-size="12">` 不缩放**：`xy` 面板里 `<g font-size="12"><text …>` 的 `font-size` 保持 12；要求宿主 `<g font-size>` 按面板因子缩放一次（d1render oracle diff 0/0）。
8. **归档 fixture 脚本旧字符串 / R71 meta 过宽措辞**：`tests/fig2_mixed/README.md:183`、`tests/fig2_mixed/make_panels.py:20`、`tests/s22_repro/compose_s22.py:38` 等仍写 "font-size never rescale"；`R71/meta.toml` note 与 M6 变异行与实测不符。

## 复现步骤

```bash
cd /home/nihao/bioagentforge/tools/svg_grid
git checkout 2c105f4 && cargo build --release --offline
BIN=./target/release/svg_grid
D1=/tmp/d1_eval/render/target/release/d1render
D1_FONT_DIR=$PWD/fontlib D1=$D1

# C/D: 三组 <g> 与组合图复用（输入 100x80，位置图）
cat > /tmp/p.svg <<'SVG'
<svg width="100" height="80" viewBox="0 0 100 80" xmlns="http://www.w3.org/2000/svg">
<rect data-panel-box="main" x="0" y="0" width="100" height="80" fill="none" stroke="none"/>
<g data-scale="position"><text x="10" y="50" font-size="12" font-family="Arial">A</text></g>
</svg>
SVG
$BIN plot-grid --input /tmp/p.svg --output /tmp/o1.svg --width 200 --height 160 --ncol 1 --plot-margin 0
grep -o 'svg_grid-[a-z]*[0-9]*' /tmp/o1.svg              # 基: 无输出（新: cell1/panel1）
grep -c '<g' /tmp/o1.svg; wc -l /tmp/o1.svg              # 基: 单行压缩 XML
$BIN plot-grid --input /tmp/o1.svg --output /tmp/o2.svg --width 100 --height 80 --ncol 1 --plot-margin 0
grep -c 'data-svg-grid-cell="0"' /tmp/o2.svg            # 基: 2（重复包一层）

# A: mask body 文本 (position 宿主) 与 pattern body 对照
cat > /tmp/m.svg <<'SVG'
<svg width="100" height="80" viewBox="0 0 100 80" xmlns="http://www.w3.org/2000/svg">
<rect data-panel-box="main" x="0" y="0" width="100" height="80" fill="none" stroke="none"/>
<defs><mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="100" height="80"><text x="10" y="50" font-size="12" textLength="50">A</text></mask></defs>
<g data-scale="position"><rect x="0" y="0" width="100" height="80" fill="#000" mask="url(#m)"/></g>
</svg>
SVG
$BIN plot-grid --input /tmp/m.svg --output /tmp/mo.svg --width 200 --height 160 --ncol 1 --plot-margin 0
grep -o '<text[^>]*>' /tmp/mo.svg                       # 基: font-size="24" textLength="100"（应为 12/50）

# B: 12pt、leading CSS 注释、继承 <g font-size>
cat > /tmp/b.svg <<'SVG'
<svg width="100" height="80" viewBox="0 0 100 80" xmlns="http://www.w3.org/2000/svg">
<rect data-panel-box="main" x="0" y="0" width="100" height="80" fill="none" stroke="none"/>
<g data-scale="position"><text x="10" y="50" font-size="12pt" style="/* note */ font-size: 12px; fill: red" font-family="Arial">A</text></g>
<g data-scale="xy"><g font-size="12" fill="#000"><text x="10" y="40" font-family="Arial">B</text></g></g>
</svg>
SVG
$BIN plot-grid --input /tmp/b.svg --output /tmp/bo.svg --width 200 --height 160 --ncol 1 --plot-margin 0
grep -o '<text[^>]*>' /tmp/bo.svg; grep -o '<g font-size="[0-9]*"' /tmp/bo.svg
# 基: font-size="12pt" 未缩放、注释挡住 12px、<g font-size="12"> 未缩放
```

**R71/meta.toml**（增补更正）：note 第 3 条「定义体按宿主策略（…position 宿主原样）」与 R71 实际不符——R71 的 `walk.rs` 只对 `<text>`/`<tspan>` 无条件改写，`position` 宿主上的 `mask`/`clipPath` body 文本被缩成 24（R58 只在坐标上走 `body_policy`）；另 M6（`None→Some(1.0)`）变异只被单测 `text_scale_factor_policy_table` 打红，证据 80/0 仍绿，meta 第 4 条称「变异 7 个实跑全红」过宽。
