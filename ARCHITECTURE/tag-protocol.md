# 标签协议（组图器接受的输入格式）

> 主库 `src/` 的**输入契约**：输入长什么样、主库认哪些构造、与 `convert/` 的分界在哪。
> 布局语义见 `layout.md`；告警见 `warnings.md`；转换器侧见 `convert.md`。

## 1. 协议必需项与兼容输入

组图器**逐图元重写坐标，不套外层 transform**。

| 项 | 形式 | 缺失后果 |
|---|---|---|
| 面板几何 | 画布盒：`viewBox`（4 个数，优先），否则根 `width`/`height` | 缺画布或尺寸非正 ⇒ **直接报错退出** |
| 缩放策略 | `<g data-scale="xy\|x\|y\|position\|none">`（逐层继承，子级覆盖） | 默认 `none`：只平移不缩放，面板不适配格子 |

策略语义：`xy` 坐标双向重映射、尺寸按 `sqrt(sx*sy)` 缩放；`position` 坐标重映射、**panel 级文字（`font-size`/`textLength`）按
`sqrt(sx*sy)` 缩放**，而点径/`stroke-width` 等尺寸不变；`none` 整块平移、内部坐标与尺寸都不重算。
**文字缩放（R71 新契约，R72 修正定义体边界）**：panel 级 `<text>`/`<tspan>` 的 `font-size`（属性与 style）和 `textLength` 随几何一起缩放——
`xy`/`position` 取几何平均 `sqrt(sx*sy)`（与 `xy` 下的 `stroke-width` 同规则）、`x` 取 `sx`、`y` 取 `sy`、`none` 不缩放；
**定义体（`defs::DEFINITION_TAGS`：mask/clipPath/pattern/marker/filter/linearGradient/radialGradient，加 `<symbol>`）自身与体内文本跟随宿主 `body_policy` 门控**：`xy`/`x`/`y` 宿主按 `Scale`/`ScaleX`/`ScaleY` 缩放，`position`/`none` 宿主保持原样（与定义体坐标的 R58 行为一致，坐标重映射不变）；**verbatim 定义体**（带 `viewBox` 的 pattern/marker/symbol、`objectBoundingBox` 的 mask/clipPath/gradient、`markerUnits="strokeWidth"` 或非法值（按 CSS 解析失败回落默认 `strokeWidth`）的 marker）自身字号在任何策略（含 `xy`）都保持原样 12（R74；否则与 renderer 映射后的单位二次缩放，d1render oracle 差 5502/428/1660 px）。**`<symbol>` 无 `viewBox` 不算 verbatim 定义体**（R75）：它画在实例 user space，自身字号/继承值与子文本（含嵌套 `<g font-size>`）一致跟随 `policy`（`position` 12→24、`xy` 24、`none` 12）；`<symbol>` 写在 `<defs>` 内由引用实例策略决定；写在 `<defs>` 外则不参与引用传播，按所在位置的继承策略（例如与 `<use>` 同在 `<g data-scale="position">` 内时自身与子文本 24），**`<defs>` 内普通元素不门控**（`<defs><g><text>` 经 `<use>` 在 position 下仍缩 24）。
只乘**绝对长度单位**（无单位、`px`、`pt`、`pc`、`cm`、`mm`、`in`；数值乘因子、后缀原样保留，`12pt`→`24pt`）；相对单位
`em`/`%`/`rem` 等与无法解析的值**原样留下**（它们本已相对父字号，再乘会双重缩放），非有限值按 W7 原样保留。
`<g font-size>` 等可继承的 `font-size` 也按同一因子缩放一次（子 `<text>` 无自有字号时随继承）；style 里 leading CSS 注释
（`/* c */ font-size: 12px`）在匹配属性名时跳过并原样保留，不破坏其余声明。点径 `circle r`/`ellipse rx,ry`/`stroke-width` 在
`position`/`none` 下仍不缩放。`<defs><g>` 里经 `<use>` 引用的普通 `<g>` 文本不是定义体，仍随引用面板策略缩放。
`convert` 出的 `<text>` 包在 `data-scale="position"` 里，所以 panel 级也随格子缩放。

**产物分组（R72）**：每个真实 `--input` 面板外层是 `<g id="svg_grid-panelN">`（N 按真实面板顺序 1 起，空垫片不编号，保留内层
`data-scale` 与 `data-svg-grid-cell` 标记）；每个产生的 `--labels` 字母 `<text>` 包在 `<g id="svg_grid-labelsN">`（N 按产生顺序 1 起，
`""` 空项不产生 `<text>` 也不占号）；每个网格格位（含空垫片）由 `<g id="svg_grid-cellN">` 包住该格的 panel 组与 labels 组，
N 按网格左到右、上到下 1 起，空垫片仍占格位编号并输出空 cell 组。输入本身已是 svg_grid 产物（含 `svg_grid-` 前缀 id 的
panel/cell/labels `<g>`）时复用既有分组、不再重复包内层；作为单一输入时整个产物复用（去掉重复白底），与其他输入混装时只给
最外层加新 panel/cell 组并由 `namespace_ids` 命名空间化内部 id 保证全文档唯一。wrapper 的 `N` 是 1 起十进制数、**不接受前导零**（`svg_grid-panel01`/`svg_grid-panel0` 不是产物，照常包 wrapper 并加命名空间，R74）；命名空间形 `X-svg_grid-labels3` 有意保留（按最后一个 `-svg_grid-` 切分，`rsplit_once`）。`dom::serialize` 输出两空格缩进的换行 XML
（`--output-svgz` 同一序列化，压缩后解压逐字节一致）；文本节点内容不插入影响渲染的空白，`<text>`/`<tspan>` 保持行内。

**已知限制（Known Issues，R73 登记）**：`src/serialize.rs` 对**非 inline 元素**（不在 `<text>`/`<tspan>`/`<textPath>` 子树）其孩子**全为纯空白文本节点**时会折叠成自闭合标签并丢掉这些空白节点（极端输入；未见渲染差异）。不属于本轮修复范围，保留现状并在此登记。

**产物不含面板盒**：`convert` 与 `plot-grid` 的产物都不再发出任何
`<rect data-panel-box="main" .../>`。老式手工输入若仍带这个隐藏 rect，作为**兼容输入**接受，
但产物里会被清除；`plot-grid` 定位面板几何时优先用它（兼容老输入），没有则回退到画布盒
（全仓历史文件中每个面板盒都与画布/相应单元格一致）。**断言面板数**用 `data-scale="xy"`
（每个真实面板恰好一个）或内层 `data-svg-grid-cell` 的格子数；不要数 `data-panel-box`。

## 2. 主库受支持的构造

`circle` / **`ellipse`** / `text` / `tspan` / `use` / `line` / `rect` / `image` / `polyline` /
`polygon` / **`path`**（2026-09-28 R5 起），外加 `stroke-width` 与 `rotate(angle, x, y)`。

- `<ellipse>` 的 `cx/cy` 是坐标对（x/y 各按自己的轴重映射），`rx` 按 x 轴、`ry` 按 y 轴缩放；
  只写了一个半径时，SVG 规定另一个**与它相等**，所以缺失的半径会按自己的轴因子补写成属性
  （`data-scale="x"` 时补写值 = 源值，因为 y 不缩放）；`position`/`none` 下两半径都不动。
  R62 起支持，之前完全未重写（`convert --check` 也不报，见 round-data/R62）。

- `<image>` 与 `<rect>` 同款处理 `x/y/width/height`；
- `<tspan>` 的 `x`/`y` 是**绝对坐标**（覆盖父 `<text>` 的当前位置），按轴独立重写、与 `<text>` 一起搬运
  ——否则 matplotlib 的 mathtext 逐字 `<tspan>` 会留在原坐标（标签静默错位）；
- `<defs>` 子树里的受支持图元**同样被搬运**（`<use>` 引用的几何因此跟着走；id 被命名空间化成
  `svg-grid-cell0-g`，`<use>` 同步指向）；
- 渲染内嵌栅格需要 resvg 的 `raster-images` feature（**已启用**）：缺它时 `resvg/src/image.rs` 在
  `not(feature = "raster-images")` 分支**直接放弃解码、只打一条 `log::warn!`** ⇒ 成品 PNG 里内嵌的
  `<image>`（matplotlib 的 colorbar 渐变、`imshow` 热图）**静默变白**。

**主库不处理**（原样留在原坐标 ⇒ 版面错乱）：**任何非 `rotate` 的 `<g transform>`**。
几何写在 CSS `style` 里的值**不重写**（例如 svglite 的 `stroke-width`）——例外：`<text>`/`<tspan>` 的
`style="font-size: …"` 随面板缩放（R71），以及 `--normalize-input-max-side` 归一化时会一并缩放 `style` 里声明的长度与
`textLength`（见 `layout.md`）。

## 3. 分界原则（2026-09-28 R5 确立，取代旧的"主库只认协议图元"）

主库要具备**最小的、完备的 SVG 表达能力**——**凡"被画出来的东西"（图元自身的几何）主库都要能表达并搬运**。

- **`<g transform>` 不属于**：它**不是图元、是坐标系机制**，效果可**等价约化**为"重写该范围内的全部坐标"，
  故主库不需要把它当成一种能力，**烘焙它归 `convert/`**
  （用户原话：*我可以直接调整这个地方的全部坐标实现整体变换*）。
- **`<use>/<defs>` 属于**：它不是"画的形状"，但组图要把**多个来源文件**的面板**内联进同一棵树**，
  **id 必须命名空间化**，否则两个面板的 `#glyph1` 会互相覆盖 ⇒ **不可约化**。
  实测：`<defs>` 里的 polyline 坐标与直写 polyline **被同样重写**。

**判据（以后遇到新构造照这个判）**：*它是「被画出来的图元」，还是「坐标系 / 引用 / 语义」？*
图元 ⇒ 主库；**不可约化**的引用机制 ⇒ 主库；**可约化为坐标重写**的坐标系机制、以及需要判断"怎么画"的
语义（paint/样式继承、`<clipPath>` 矩形化、非轴对齐 `<image>` 翻转）⇒ `convert/`。

## 4. `<path>` 的保真边界

- 坐标按轴重写：`H` 只动 x、`V` 只动 y、`A` 的 `rx/ry` 按轴；**`A` 的 `x-axis-rotation` 与两个 flag
  一个字节都不许动**；小写（相对）命令当矢量按轴缩放；隐式重复照展。
- **唯一不能保真的情形**：**非等比缩放（`sx ≠ sy`）撞上旋转的椭圆弧** ⇒ 该弧**展平成折线**
  （容差 `DEFAULT_TOLERANCE = 0.02` 源单位 ≈ 0.2 px，与 `src/convert/path.rs` 同值、两侧注释互指）；
  其余命令保真重写。
- **主库的 path 只搬、不改语义**：填充/描边 → polygon/polyline 形态（`fill-rule`、显式闭合、多子轮廓拆分）
  **仍只在 `convert/` 做**——走 convert 的链路一切照旧；**直接喂主库**的 path 保持原形态、只重写坐标，
  字形孔这类语义问题因此只在 convert 侧解决（见 `convert.md` 的出形态决策表）。
- **双实现防漂移**：主库 `src/path/` 与 `src/convert/path.rs` 各有一份 path 处理（用户裁决"直接做进主库"）。
  缓解：**同一容差常数、同一语义、两侧模块注释互指**；任何一侧改 path 语义时**必须同时看另一侧**。
- **镜像（负）等比 + 旋转弧**：单轴镜像会翻转弧的**手性**，必须翻转 `sweep` 并取反 `x-axis-rotation`；
  而守卫只判 `|sx| ≠ |sy|` ⇒ 该情形会漏掉、静默失真。**当前 CLI 不可达**（`sx,sy = cell/panel` 恒正；
  `rel_*` 拒绝负值；`sx = sy < 0` 那种是 180° 旋转、保手性），故**只登记**：若将来引入翻转，
  必须在此处补 sweep/rotation。

## 5. 失败口径

- **结构垃圾 fail-closed**：缺画布盒（`viewBox` 与根宽高都不可用）、非 `svg` 根、非正画布尺寸等 ⇒ **报错退出并列出位置**，不产图。
  半成品/带 `data-scale` 但结构不完整的输入在 `convert` 里除非 `--force` 否则报错退出 1（不静默双重缩放）。
- **属性值层面的宽松**（2026-09-28 R6）：畸形 `<path d>` 与非有限数值（`nan`/`inf`）⇒
  **警告（W7）+ 原样透传/写入**，`rc` 与产物字节都不变（理由：浏览器对轻微畸形的宽容有道理，
  R5 的严格解析曾把"以前跑得通的输入"变成整图 exit 1 ⇒ 通配面收窄）；
  而**属性串根本不成形**（如 `rect x="abc"`）**仍 fail-closed**——那是另一种错误，不可能来自 convert。
- **非有限数值的入口把关尚未落地**（R65 待做）：`convert --check` 现在对 `1e999`/`nan`/`inf` 这类
  "能解析成非有限值"的数值仍报 compatible（判据是 `parse::<f32>().is_err()`，`1e999` 解析成功得 `inf`），
  而 `rect x="abc"` 这类"根本不成形"的**已经** fail-closed。计划让两者一致（解析失败 **或** `!is_finite()` 都拒），
  在那之前别把 `--check` 的 compatible 当成"合成后几何一致"的保证。
- **信任边界**（R64 评审 P2-2 登记）：`plot-grid` 对**已带协议标记**的输入（已转换面板、组合产物、或仍带老面板盒的输入）按"已转换"处理、1:1 贴图，
  **不跑 `convert/scan.rs` 的结构检查** ⇒ 其中的 `<switch>`/`<foreignObject>` 会静默透传进产物
  （`rc=0`、产物写出）。要拦它们，请对**原始**输入先跑 `convert --check`（R64 起这两类标签 fail-closed）。
