# 组图首选路线：`svg_grid`（文件级矢量组图）

> **首选路线**——**所有组图默认走这里**，包括全 R、同会话的情形（面板先各自落成 `.svg`，再交给 `svg_grid` 组）。
> **panel 从哪来见 `00_native_plots.md`**（原生出图优先）；本文件只负责把已有 `.svg` 拼成成品。
> 走不通才回退 `02b_cowplot_assembly.md`（判据下节）。
> 协议/布局/依据见 `tools/svg_grid/ARCHITECTURE/tag-protocol.md` 与 `…/layout.md`。

## 为什么默认走这条

面板跨语言/跨步骤是常态，文件级是唯一通用解；成品保留矢量（`.svg` 主素材，`.png` 仅预览）。


## 什么时候才回退 `02b`（cowplot）

**判据三条**，任一成立才回退：① 转换器对面板 **fail-closed** 且无法改用受支持方言（`svglite`/matplotlib/RDKit）重出；② `svg_grid`（含 `convert`）**不可用**（没编译/环境不支持/离线构建失败）；③ 面板**拿不到独立 `.svg`**（只能会话内对象组合）。清单/代价见 `02b_cowplot_assembly.md` §0。

## 流水线

```
① 出图：每 panel 单独出，png+svg 成对同名
     R : ggsave(..., device = svglite::svglite)
     matplotlib: rcParams["svg.fonttype"]="none"  # 保留 <text>，不要转轮廓
                 savefig(name.svg, format="svg")
② 转换：svg_grid convert --input panels/A.svg --output tagged/A.svg
     加 data-scale 分组（不含面板盒）；外源方言译为协议图元；描边图元补显式 stroke-width
③ 计划：同一套输入/布局参数加 --plan，读「每格多大 / s / 要不要先归一化」
     svg_grid plot-grid --input tagged/A.svg --input tagged/B.svg \
         --plan --width 4961 --ncol 2 --labels
④ 组图：一行一次调用，只给"内容"与列数（需要时先把面板缩到 --plan 的格宽）
     svg_grid plot-grid --input tagged/A.svg --input tagged/B.svg \
         --output row1.svg --width 4961 --ncol 2 --labels
⑤ 纵向拼：把各行块当外层输入
     svg_grid plot-grid --input row1.svg --input row2.svg --input row3.svg \
         --output Figure.svg --output-png Figure.png --png-dpi 600 --ncol 1 --width 4961
```

## 文字转曲（glyph outline）

有些工具把字转成轮廓（`.svg` 只剩 `<path>`，无 `<text>`）。R71 起**真 `<text>` 字号随格子按几何平均缩放**（`data-scale="position"`），**转曲字形是普通几何、会被两轴独立拉伸**；只有"非等比拉伸的图"才明显变形，不是 `svg_grid` 拉坏字，也不该靠改 `data-scale` 或手改字号去"修"。

- **默认会提示**：`plot-grid` 检出 high 置信度转曲组时，非 `--verbose` 也在 stderr 打一行 W10；`--verbose` 给候选清单；`--traced-text=off` 只静默提示，不改渲染/退出码/产物。
- **诊断**：`svg_grid convert --input panel.svg --check --report-traced` 打逐候选报告（干跑，不写产物）。
- **处置**：① 不拉伸→不用管；② 需拉伸→**重新出图、避免转曲**：matplotlib `rcParams["svg.fonttype"]="none"`（默认，别改 `"path"`）；R 用 `svglite`；其他工具导出时关闭 "convert text to outlines/paths"。实在不能重出才手改 SVG（轮廓换回 `<text>`）。
- **检测器偏保守**：宁可漏报也不误报；极宽环形标签（bbox 高/宽 <0.28）和白色填充散点标记会被排除。

**组图期不需 `--height`/`--rel-*`**：

- 省略 `--height` → 画布高由"各行自然高 + gap + 上下 margin"推出（margin 是画布高百分比，`H = (Σ行自然高 + gap·(行数−1))/(1−top%−bottom%)`；带字母带时 `top=max(1.2%·H, 字母带)` 联立），**该值就是输出画布宽高**（`viewBox` 与 PNG 像素）；
- 省略 `--rel-widths` → 列宽按各面板 canvas 纵横比分配 ⇒ 零变形；
- 省略 `--rel-heights` → 各行按自然高。

`--rel-*` 仅在偏离自然尺寸时给，语义是乘在自然尺寸上的倍数（只算比值）。

## 硬规则

| 项 | 规则 |
|---|---|
| 面板几何 | 画布盒（`viewBox`，否则根 `width`/`height`）；转换器不补面板盒，产物不含 `data-panel-box` |
| 尺寸 | `--width`/`--height` 就是输出画布（SVG 与 PNG 同一尺寸）。**只给 `--width` 即可**；显式给 `--height` 时按"填满画布"布局（需自行保证与内容比例一致） |
| 格子比例与变形 | `--rel-*` 只决定**格子之间的比例**，与最终画布宽高**互不冲突**——拼出来永远是一个填满的矩形，同层各块共享同一列宽/行高（块内部比例再极端也不影响这一点）。要留意的只是：面板被**两轴独立**缩放去填满格子，若某格的宽高比 ≠ 该面板画布的宽高比，**该面板内容会被非等比缩放**（圆点变椭圆、线宽一边粗一边细），工具会告警。默认（省略 `--rel-*`）格子按各面板纵横比分配 → 天然等比；显式给 `--rel-*` 就按你给的比例分配 |
| height 与 rel 的关系 | **显式给 `--width/--height` 时完全正交**：画布你定，`rel_*` 只在矩形内重分配格子。**省略 `--height`（auto）时**，`--rel-heights` 还会**决定推出的画布高**（画布高 = Σ行高，行高 = 自然高 × 倍数）——此时它不只是内部比例 |
| 缩放语义 | 重写坐标并缩放 `font-size`/`textLength`（`xy`/`position` 几何平均、`x`/`y` 轴因子、`none` 不动；绝对单位含 `pt/pc/cm/mm/in`、相对单位原样；定义体文本跟宿主 `body_policy`；`stroke-width` 仅 `xy` 缩放）→ 见下节 |
| 字母开关 | **不传 `--labels` = 不加字母**；**裸传 `--labels` = 自动编号 A/B/C…**；但自动编号**每次调用都从 A 重新开始**，所以逐行组图时**必须逐行显式给该行的字母**（`--labels A,B` / `--labels C,D,E` / `--labels F`）；`--labels none` 关闭 |
| 字母字体 | 默认 **`Arial`** + 粗体；族名可换成任意族或 **CSS 列表（回退链）**。字体**只**从字体库读（`$HOME/svg_grid/fontlib`）、不读系统字体 ⇒ 缺族（`--labels` 用的族）在**所有输出格式**都 rc=3、不写产物、不静默回退；`--plan` 不读字体。细则（serif 写法、`--list-fonts`/`--font-dir`、`fontlib/setup.sh`）见 `01_canvas_layout.md` §2 |
| 字母空间 | 用 `--labels` 且**未显式给 `--plot-margin`**（裸 `--plot-margin` 也算未显式给）时，会自动留出字母带（`top` 与默认 1.2% 取 `max` 联立）；显式给了 margin 就尊重它；太小则字母**内移到画布内**（W5 说明，`--verbose` 下）|
| 字母加在哪层 | **只为"拥有该面板作为直接输入"的那一次调用加字母**；**组合图本身（行块）绝不要加字母**。嵌套时：各行为自己的面板加字母，**外层不要传 `--labels`**——传了会给行块整体重新编号，造成**字母重号/串位**（中途给组合图加字母是最常见的错法；**现在直接 rc=2 报错**，不再是静默重号）；某格要跳过就留空（`--labels A,,C`）。平铺图（一次调用）则天然就是"最后一步加" |
| 空位/垫片 | 用 `--input none` 在序列里插一个空白格（R 的 `plot_grid(NULL, pp, NULL, rel_widths=c(0.08,1-0.16,0.08))` 等价物）；垫片的自然纵横比按 1:1 计，可用 `--rel-widths` 调 |
| 边距 | `--plot-margin` 是**画布长宽百分比**（左右=`W×p%/100`，上下=`H×p%/100`），默认四边各 `1.2%`；给 1 个值时**四边同值**，给 4 个才是 `top,right,bottom,left`（各按对应轴）；写 `%` 报 usage 错；`0` 仍是 0；每次调用累积（上一次留白已是输入图的一部分） |
| 描边宽度 | 描边图元必须**带显式 `stroke-width`**（自身或祖先声明）；靠默认值的图元放大后不会变粗（转换器会自动补齐） |
| 位图 | 位图面板（渲染器出图、`imshow` 热图、colorbar 渐变）以内嵌 `<image>` 进入成品，属正常 |
| dpi | `--png-dpi`（默认 600）**只写 PNG 的 pHYs 元数据**，不改像素数 |

**交付前必须成立的 5 件事**：① 每格 `sx=sy≈1`（`--plan` 读出）；② 每格宽高比==面板画布宽高比；③ 转换产物不含 `<path>`/`<use>`/`<g transform>`；④ 外层拼装 `--plot-margin 0`；⑤ **一行内的面板等宽等高**。（字母/配色/命名/图注见 `01`/`03`/`04`；判据见 `05`。）

## 位图 panel

位图 panel（ChimeraX pose、`imshow` 热图、外部图片）**可以**与矢量 panel 混排：位图以内嵌 `<image>` 进入成品（正常且预期）。**做法**：给位图造"只含 `<image>` 的包装 SVG"，再走正常流水线：

```xml
<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"
     width="W" height="H" viewBox="0 0 W H">
  <image x="0" y="0" width="W" height="H" preserveAspectRatio="none" xlink:href="data:image/png;base64,…"/>
</svg>
```

要点：

- **`viewBox` 用将要占据的格子尺寸**（非 PNG 原生像素）→ 组图 `s=1`，不需 `--normalize-input-max-side`、不告警。用原生尺寸而格子更小→W1。
- **必须写 `preserveAspectRatio="none"`**：SVG 默认 `xMidYMid meet` 留白居中，与主库按 `x/y/width/height` 拉伸相反。
- **清晰度 = 原生像素→格子像素倍率**：>1 放大糊；让格子≥原生像素或回渲染端重出。
- **矢量 panel 按目标尺寸出图**：matplotlib SVG `viewBox` 单位是 **pt**（`figsize×72`），按设计尺寸出的画布比 600 dpi 格子小 `600/72≈8.33` 倍——直接放 `s≈8.3`。

## 让面板落在它将要占据的尺度上（关键）

R71 起**文字随面板缩放**：panel 级 `font-size`/`textLength` 按几何平均 `sqrt(sx*sy)`（`xy`/`position`）或轴因子（`x`/`y`）缩放，等比缩放时文字相对大小**与设计一致**（像同一张图片放缩）；`em`/`%`/`rem` 等相对单位与 style 里的前导注释原样保留（注释不挡住 `font-size` 重写），`pt`/`pc`/`cm`/`mm`/`in` 数值×因子后缀保留；定义体（mask/clipPath/pattern/marker）内文本跟随宿主 `body_policy`（`xy`/`x`/`y` 缩、`position`/`none` 原样）；继承的 `<g font-size>` 也缩放一次。非等比拉伸时单一字号只能近似（W2），点径与 `stroke-width` 在 `position`/`none` 下仍不缩放——`s ≈ 1` 仍最保真。

**正规做法：不再手算格宽 —— 让工具算（`--plan`，只读、不出图）。**

给**与真跑完全相同**的输入/布局参数（`--ncol/--rel-*/--width/--height/--plot-margin/--gap`），加 `--plan`：

```
$ svg_grid plot-grid --input tagged/E.svg --input tagged/F.svg --plan --width 4961 --ncol 2 --labels
canvas 4961x1902.082
#0 tagged/E.svg  canvas 1052x744  cell 2456.500x1737.297  s=2.335x2.335  Δ+0.00%
note: #0 is not at its cell size (s=2.335); re-emit it at the cell size first:
svg_grid plot-grid --input tagged/E.svg --output tagged/E.cell.svg --width 2456.500 --ncol 1 --plot-margin 0 --normalize-input-max-side 2456.500
#1 tagged/F.svg  …（每个输入一行，形状同上）
```

`canvas` 是成品画布（最终 `.svg` width/height、PNG 像素）；`cell` 是格子；`s = 格子÷面板画布`（`Δ` = 非等比部分，`0.00%` 即不变形）。`note:` 说输入要不要归一化，要就**照抄下一行**：按格宽出图 + 归一化到格长边 ⇒ 画布等于格子 ⇒ 组图**不用再带** `--normalize-input-max-side`。计划与真跑共用布局计算；改 `--rel-*`/`--width`/`--plot-margin` 再跑。

代价：**逐行按各自格宽归一化 ⇒ 不同行纸面字号不同**（如 5.85/3.96/9.10 pt）。这是"保证 `s=1`"的必然结果；要让全图字号一致，可让各行格宽相同，或接受文字按行缩放（R71：字号随该行 `s` 缩放，比例不变但各行不同）。

**同一行内的面板必须"同宽 + 同高"**：行内共享行高，`s` 由 `格长边÷面板长边` 决定——两面板**不同高**时必然一个放大一个缩小（实测同行 `2180×1500` 与 `2180×2500`：`1875/1500=1.25×` vs `1875/2500=0.75×`，5.0→3.75 pt；逐格归一化只保 `s=1`，改不了该倍率）。**定版前把同行面板画成同尺寸**，则每格 1:1。校验：两张等宽 `W₀`、等高 `H₀` 面板，当 `(2·W₀+gap)/(1−left%−right%)=W` 且 `H₀=H·(1−top%−bottom%)` 时格即 `W₀`、`H₀`（例左右各 `0.5396%`@W=4448 ✓）。

**替代做法**（面板未出图或想一次定死）：**出图端**按目标尺寸画——`figsize` 与所有 pt 尺寸（字号、线宽、标记、刻度）同乘 `k = 目标格子宽÷画布宽`。注意 matplotlib 部分 rcParam 是**字号倍数**（`legend.handlelength/borderpad/labelspacing`），随 `font.size` 缩放，**不能**再乘。**要求全图纸面字号一致首选这条**（`figsize(in)=格px/600` + 统一 base 字号）；逐格归一化只适合"各路面板本就按同一 scale 出图"。R71 后这不是必须的（等比放缩文字会跟着放大），只是 `s=1` 时点径/线宽/相对单位也全无残余。

**出图端别把字号放大超过 `s`**：matplotlib 轴外元素（标题、y 轴标签、图例）出图时按点烘死，放大超过 `s` 会被裁或压到刻度上；`k = s` 是出图端唯一可证安全档位。

**核对 `s` 的方法**：用**带 `data-scale` 标签**的元素坐标反解（`sx=(out.x−格原点)/(in.x−画布原点)`，原点从同一元素在输入/输出的平移反推）；**不要**用 `data-panel-box`（产物不含面板盒）。

**断言面板数**用 `data-scale="xy"` 或内层 `data-svg-grid-cell` 的格子数；产物不含 `data-panel-box`。产物按 `svg_grid-cellN` → `svg_grid-panelN`/`svg_grid-labelsN` 分组（N 从 1 起；空垫片占 cell 号、无 panel 号；空 label 不占号），缩进两空格、每个组 `<g>` 独立成行；输入若已是 `svg_grid` 产物（`svg_grid-` 前缀 id）则复用既有分组不再重复包内层（混装时只加新外层 panel 并由命名空间去重）。

## 嵌套拼装

1. **逐行组图**：`--ncol <行内面板数>` + `--width`，**不给 `--height`、不给 `--rel-*`** → 行块画布 = 内容自然尺寸。
2. **纵向拼**：把行块当外层输入，`--ncol 1` + `--width` + **`--plot-margin 0`**（同样不给 height/rel）→ 行块按各自自然高叠起；同层各块**共享同一列宽**（块内部比例再极端也一样）。
   外层**必须显式给 `--plot-margin 0`**：不显式给时默认四边各 1.2% 会把行块整体再缩一次（`(W−2×1.2%·W)/W = 0.976`），最终 `s = 行级 s × 0.976` 而非 1——**静默的 2.4% 压缩**。
3. 字母在**第 1 步**（行调用）加；**外层不传 `--labels`**（见上表）。
4. 想改某行高度占比才在外层给 `--rel-heights`（倍数，如 `1.05,1,1`）。这**会改变该行格子宽高比** ⇒ 该行面板被纵向拉伸（工具告警）；要既改行高又不变形，得改画布宽或该行面板纵横比。
5. **行调用的 `--plot-margin` 用 4 值给**：单值会让该行块**上下也按同一百分比**留白 ⇒ 成品高被顶高。想"横向留白、竖向交给外层"就用 `0,m,0,m`（`top,right,bottom,left`，各按对应轴百分比）——**`m` 必须等于格子模型里的横向 margin 百分比**（见条目 8），否则行字号漂移。
6. **同纵横比的面板优先用"单次 flat 调用"**：逐行 + 外层只在各行纵横比**不同**时才必要。同纵横比硬走逐行时，行块自带的上下 margin + 字母带会顶爆 A4——实测 2×3 逐行拼出 `4961 × 7618`（≠ 7016），外层强拉 `--height 7016` 则 `sy = 0.918`（纵向压缩 ~8%，触发 W1/W2）。改用**一次 `--ncol 2` flat 调用** + `--width 4961 --height 7016` 即精确命中 A4、`sx = sy ≈ 1`。
7. **字母带按行累加**：逐行加 `--labels` 且未显式给 `--plot-margin` 时，**每行都自动留一条字母带** ⇒ 成品高 ≈ Σ(各面板按画布宽归一后的高) + 行数×(字母带 + 底部边距)。实测每行 ~150 px（S36：内容 7650 → 8168 px，+6.8%）。**别把"成品高 ≠ Σ面板高"当出错**——反推面板尺寸会系统性偏大。**要让成品高精确等于 Σ 面板高**：把它们当"**一行内 n 格**"（一次给 `--labels A,B,C,D`），或先拼成一整张面板再单输入——都只留一条字母带（代价是失去逐行独立排版）。
8. **行调用自动字母带的横向内缩 = 默认 `--plot-margin`（1.2%·W）**：`s = 1` 的前提是"格子模型里的 margin"与"行调用留给字母带的边距"相等。若给行调用显式 `--plot-margin ≠ 1.2%`（或用 4 值改了横向值）、或改画布宽使自动内缩 ≠ 1.2%·W，该行面板就被 `(W−2×0.012W)/W = 0.976 ≠ 1` 缩放；R71 起字号随该 `s` 一起缩放（等比无残余），但整块图的相对尺度变了（W1 会报，加 `--verbose` 才看得见）。

## 跑完必须读 stderr（加 `--verbose`）

`plot-grid` 把"看着成功其实悄悄错"的情形打成 stderr 告警；默认成功路径只打 **W7 与 W10**，其余要 `--verbose`。**W1–W7/W9/W10 非致命**（退出码与产物不变）；**W3/W8 是硬错误**（rc=2/3、不写产物）。每条告警自带修法，清单见 `ARCHITECTURE/warnings.md`。**跑完加 `--verbose` 看 stderr**。

- **量 `s` 时区分层**：层内格级 `s` 应为 1，与原始面板→成品总缩放（归一化倍数）不是一回事。
- 转换器另会报一条**看着吓人、实际多无害**的告警（`<style>` CSS 块不被解析）：matplotlib 的 `<style>` 通常只声明 `stroke-linejoin`/`stroke-linecap` 等装饰属性、无东西需重算。**判断**：块内出现长度 / `font-size` 才真没被缩放。

## 出图端/调用方仍须自己做的四件事（工具管不了）

**其余"出图端坑"都已进工具**（mathtext/`<tspan>`、祖先 `<g transform>`、`textLength`、零面积描边路径、字形孔、`clipPath`、非等比 `<image>`），遇事由 stderr 出声（`--verbose`）。归调用方四件：

1. **`Path.to_polygons()` 默认丢开放子轮廓**：matplotlib `closed_only=True` 会整批静默丢掉无 `Z`/末点≠首点子轮廓 ⇒ 传 `closed_only=False`，按仅描边处理（`<line>`/`<polyline>`+显式 `stroke-width`）。
2. **`pdftocairo -svg` 的 `-x/-y/-W/-H` 静默失效**（永远整页 viewBox）⇒ 事后按 `viewBox`/`<g transform>` 裁。
3. **幂等核对看 PNG、不看 svgz**：matplotlib 往 SVG 写 `<dc:date>`（派生 clip-path id）⇒ 同一输入重跑 `.svgz` **字节会变**；判据是"PNG 逐字节/像素一致"。
4. **CJK 面板静默缺字**：matplotlib `font_manager` **默认不索引 `.ttc` 集合**，本机 CJK 字体只有 `.ttc` ⇒ `font.serif="Noto Serif CJK SC"` **匹配不上**、静默回落无 CJK 的 `DejaVu Serif`（PNG/SVG 照出、退出码 0，stderr 冒 `UserWarning: Glyph NNNNN missing from font(s)`）。① 出图脚本开头 `fontManager.addfont("/usr/share/fonts/opentype/noto/NotoSerifCJK-Regular.ttc")`，用**注册后 face 名**（实测 `Noto Serif CJK JP`，不是 `SC`）；② **字形覆盖逐符号查**：CJK 字体不含 `⋔ ⊣ ⊸ ⊥ ⊤` 等数学/转向符号，matplotlib 只对整段文本选一个 family、**不逐字回退** ⇒ 缺哪个静默丢哪个（实测 `⊣` 整字消失，改 `—|`）；③ 交付前把 `Glyph ... missing` **一律当失败**（死白带只查"有没有墨"，查不出缺字）；别跟其它 warning 一起 `grep -v`。

## 交付前核查

自查见 `05_checklist.md`（五项，**vision 目视成品图是硬步骤**）。不变量已并入「硬规则」表与「交付前必须成立的 5 件事」；程序化判据**只跑一个脚本**：

```bash
~/.venv/bin/python tools/svg_grid/scripts/check_deliverable.py <成品.png> --margin <本图预算> [--gap]
```
