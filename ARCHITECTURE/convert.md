# 转换器 `src/convert/`（外源方言 → 协议格式）

> **R42 起是主库的一个模块**（此前是独立 crate `convert/`，随迁删除了它自己的 `[[bin]]`）：
> 组图路径 `src/`（除 `src/convert/`）不依赖它，它也不改组图逻辑与依赖。入口是 `svg_grid convert`
> 子命令（`src/cli/convert.rs` 薄壳）与 `plot-grid` 的自动转换（`src/plan.rs` 进程内调用）。
> 协议与分界原则见 `tag-protocol.md`；主库的 path 只搬坐标，**"填充/描边 → polygon/polyline"
> 这类语义定型只在 `src/convert/` 做**。

## 1. 职责与边界

- **翻译手段**：`<g transform>` 烘焙进叶子坐标（含 `clipPath` 一致性）、`<use>`/`<defs>` 按引用展开后删除、
  `<path d>` → `<polyline>`/`<polygon>`、文字 `translate(x y) rotate(a)` 与裸 `translate(tx,ty)` 归一化为
  `x/y + rotate(a x y)`、`<image>` 的**轴对齐（含非等比）**缩放与翻转烘焙进 `x/y/width/height` 并补
  `preserveAspectRatio="none"`、`clipPath` 体内的矩形 `<path>` 矩形化为 `<rect>`、
  **描边图元补显式 `stroke-width`**、`style` 百分比解析。
- **纯平移**的祖先可**精确**烘进 `<text>`/`<tspan>` 的 `x/y` 与 `rotate(a,cx,cy)` 中心
  （依据 `T(e,f)·R(a,cx,cy) == R(a,cx+e,cy+f)·T(e,f)`）；**带缩放/旋转的祖先**仍 fail-closed
  （烘进去会静默改变字号/朝向）。
- `translate_dialect` 的阶段顺序：`normalize_transforms` **先于** bake，否则 svglite 的
  `translate(x,y) rotate(a)` 文本碰上平移祖先会先被写入 x/y、再也归一化不了。
- **`<path>` 一项如今主库也能搬，但 convert 仍要转**——"填充/描边 → 形态"是 **paint 语义**（见 §3）。
- **`src/convert/` 与主库各有一份 path 处理**（用户裁决"直接做进主库"）：同一容差常数（`0.02` 源单位）、
  同一语义、两侧注释互指（防漂移，见 `tag-protocol.md` §4）。

## 2. 仍然 fail-closed 的构造（其余都已能进流水线）

非 `<svg>` 根、嵌套 `<svg>`、`<symbol>`、解析不到的 `<use>`、**祖先带缩放或旋转的 `<text>`**、
**非轴对齐**的 `<image>` 变换、非轴对齐矩形的 `clipPath` 子轮廓、逗号分隔的 `viewBox`、非正画布尺寸、
`<defs>` 内可渲染图元（允许出现的是 `<clipPath>` 下的 `<rect>`，须与几何同策略，裁剪框才跟着缩放）、
以及未验证的第三方导出（Inkscape/Illustrator）。

**失败必须响亮**：遇到不能处理的构造**报错退出并列出位置**，绝不产出"看起来成功"的错图
（本机实测过 R `cowplot` 文件级组图**静默产出 0.00% 墨量的全白图**，仅告警、退出码 0——正是要避免的失败模式）。

## 3. `<path>` 的出形态决策表

`src/convert/translate/shapes/`（原 `shapes.rs`，R8 拆成目录）。**这是"字形孔被填实"的关键。**

| 情形 | 出形态 |
|---|---|
| 只填充 | 全部子轮廓合进**一个** `<polygon>`，**每条子轮廓显式闭合**（首尾点不等就补首点）；`fill-rule` **照抄，不改成 `evenodd`** |
| 只描边 | 每条子轮廓一个 `<polyline>` |
| 填充 + 描边 + **多**子轮廓 | 拆成"只填充 polygon（`stroke="none"`，连 `style` 里的 stroke 声明也删）+ 每子轮廓只描边元素（`fill="none"`）" |
| 填充 + 描边 + **单**子轮廓 | 保持修复前形态（`closed` ⇒ polygon，否则 polyline），**逐字节不变** |

**为什么（两条都是实测出来的）**

1. **不合并** ⇒ 字形（外轮廓 + 内轮廓在**同一条 path 里**、常无 `Z`、无自身 `fill`）被拆成各自 nonzero
   填充的图形 ⇒ **孔被填实**（真实 `pdftocairo -svg` 产物复现）。
2. **合并但让环开放** ⇒ 环之间的"连接边"是**真实边**，会改变绕数（实测源渲染 (31,29) 为黑、转换后为白）；
   **显式闭合**后连接边正反各走一次、净绕数贡献 0，填充域等于源"所有子轮廓共用同一 `fill-rule`"的语义。
   同理，合并后的 polygon 若仍带 `stroke`，连接边会被描出来（实测两个互不相连的闭合矩形被一条对角黑线连起来）
   ⇒ 多子轮廓 + 描边**必须**拆成 fill/stroke 两类元素。

> ⚠️ **上面第 2 条的"净绕数贡献 0"只对 N=2 成立**（2026-11-22 实测，见 `PROGRESS.md` Known Issues 第 2 条）：
> `<polygon>` 的**隐式闭合**还会从整串末点连回整串首点，于是 N 条 bridge 构成一个经过 N 个子轮廓起点的**闭环**。
> N=2 时两条 bridge 是同一线段正反走、面积 0；**N≥3 时闭环是真多边形**，圈内 winding ±1 ⇒ 内孔被填死
> （真实 matplotlib `svg.fonttype: path` 产物：46 条 ≥3 子路径 path 全部命中，24/94 字孔翻转）。
> 现有测试只覆盖 N=2，故全绿。**修法方向**：`subpaths.len() >= 3` 的填充路径不要合并成单 polygon，
> 直接输出展平后的 `<path>`（M/L/Z，resvg 完整支持、语义无损）。

**已知边界**：判断"是否有描边"只看该图元**自身**的属性/`style`；描边只来自祖先 `<g stroke=…>` 时，
多子轮廓填充路径仍会画出连接边——两个受支持方言都把 paint 写在图元自身（实测 0 例），**明确不做**。

**未采用**：直接 fail-closed（多子轮廓 + 描边在 ggplot2 `geom_sf` 多环、matplotlib `PathPatch` + `edgecolor`
下是真会出现的，拒收会逼调用方回到栅格化）；强行改成 `evenodd`（会改变重叠子轮廓的并集语义）。

**调用方自己的矢量手术仍要小心**（工具管不了）：matplotlib 的 `Path.to_polygons()` **默认
`closed_only=True`**，会把开放子轮廓（无 `Z`、末点 ≠ 首点）整批静默丢掉 ⇒ 必须传 `closed_only=False`。

## 4. 幂等语义：校验先行，协议标记判完整产物

任何输入都**先跑完整校验**；判据**不依赖面板盒**（产物不再发出任何
`<rect data-panel-box="main" .../>`）：

- **完整转换产物**：根元素只有恰好一个元素子节点 `<g data-scale="xy">` 且没有老面板盒 ⇒
  判为已转换，退出 0；若显式给了 `--output` 就**逐字节复制过去**。
- **组合产物**：树内带 `data-svg-grid-cell` 包裹且没有老面板盒 ⇒ 判为已转换，不二次
  convert（避免再套一层 `data-scale="xy"` 双重缩放），同样逐字节复制。
- **兼容老输入**：仍带 `data-panel-box="main"` 的老产物若去掉面板盒后恰是上述完整转换产物
  （一个 `<g data-scale="xy">`），按兼容输入接受并**清除面板盒**后写出；其余带 `data-scale`
  但不完整、或老面板盒没有 `data-scale` 的半成品，不 `--force` 一律报错退出 1
  （明确提示 `--force`，不静默双重缩放）。`--force` 重新转换并仍然不写面板盒。

**原因**：修复前只要输入含 panel box 就跳过全部校验、且显式 `--output` 也不写文件却退出 0——
成批跑时下一级会以"文件不存在"莫名失败而退出码报成功，属**静默失败**。

**幂等核对看 PNG、不看 svgz**：matplotlib 会往 SVG 写 `<dc:date>`（并由此派生 clip-path id），
同一输入重跑 `.svgz` **字节会变**；判据应是"PNG 逐字节/像素一致"。

## 5. 输入来源兼容性（2026-09-16 实测，2026-09-20/27 更新）

| 来源 | 图元构成 | 结论 |
|---|---|---|
| R `svglite`/`ggplot2` | 绝对坐标、`<path>` = 0；circle/rect/line/polyline/polygon/text + `<clipPath>` | **已可适配**：跑 `svg_grid convert` 后可直接组图（真实 panel 端到端跑通）；`textLength` 随归一化一起缩放 |
| Python `matplotlib` | `<path>` 292、`<use>` 436、带 transform 的 `<g>` 42、`<image>` 6 | **已可适配**：由翻译层吸收（烘焙/展开/path 转换/位图翻转）；S22 端到端验证。**自动 mathtext**（对数轴/`LogNorm` 色标 → `<g translate><text><tspan x y>`，源码里一个 `$` 都没有也会出现）与**多行文本裸 `translate`** 也已支持（2026-09-20） |
| 外源 PDF `pdftocairo -svg` | 字形轮廓 `<use>`→`<defs><g><path>`（无 `Z`/无自身 `fill`）、`<clipPath>` 内 `<path>`、非等比 `<image>` | **已可适配**（2026-09-20）：字形孔靠"单 polygon + 显式闭合"保留、clip `<path>` 矩形化、非等比 `<image>` 烘框。**仍须调用方处理**：`-x/-y/-W/-H` 对 `-svg` **静默失效**（poppler 行为，永远整页 viewBox）⇒ 事后按 viewBox/`<g transform>` 裁 |
| 栅格（PNG/JPEG、ChimeraX 渲染） | — | 主库支持 `<image>` 坐标搬运，可随面板进入成品（矢量图内含一小块位图）；**保持 600 dpi 原分辨率、不降采样** |

## 6. 非有限值门：只拦 composer 真会改写的属性（R67）

`src/convert/finite.rs::unusable` 的判据是**组图路径真的会解析/改写**，不是 SVG 规范。
表驱动 `CLASSES`（tag + attrs + units 门 + strict）：

| 类 | 属性 | units 门（默认） | 严格度 |
|---|---|---|---|
| `tspan` | x, y | 无 | 非数/非有限都拒 |
| `linearGradient` | x1, y1, x2, y2 | `gradientUnits`（obb） | 同上 |
| `radialGradient` | cx, cy, r, fr, fx, fy | `gradientUnits`（obb） | 同上 |
| `pattern` | x, y, width, height | `patternUnits`（obb） | **只拒非有限**（`50%` 合法，`tile_number` 静默保留） |
| `mask` | x, y, width, height | `maskUnits`（obb） | 非数/非有限都拒 |
| `filter` | x, y, width, height | `filterUnits`（obb） | 同上 |
| `marker` | markerWidth, markerHeight, refX, refY | `markerUnits`（strokeWidth） | 同上 |
| `fe*` | x, y, width, height | `primitiveUnits`（userSpaceOnUse） | 同上 |

units 门沿 `href` 继承（gradient↔gradient、pattern→pattern、filter→filter），带环保护。
**为什么门控**：合法的 obb 百分比（`<radialGradient r="50%">`、`<pattern x="50%">`）是 composer
的合法输入，一律拒会误杀；只有解析后的 units 让 composer 真的 `parse_f32` 时，非数/非有限才必然坏。
非有限值在任何 units 下都不是合法 SVG 数，所以 strict 类对 `1e999` 一律拒。

**已知不在类**（composer 不解析或只做非数值语义，语义不变）：`rect` rx/ry、`text`/`tspan` dx/dy、
`stroke-dasharray`/`stroke-dashoffset` 的属性形式、`textPath` startOffset、`pathLength`、CSS 规则
（`<style>` 里的 `stroke-width:1e999`）、`feComposite` k1/k4、`feConvolveMatrix`
order/divisor/bias/targetX/kernelMatrix、`feDistantLight` azimuth/elevation、`feSpotLight`
limitingConeAngle/specularExponent、`feDiffuseLighting` surfaceScale/diffuseConstant、
`feSpecularLighting` specularConstant、`feComponentTransfer` slope/intercept/amplitude/exponent、
`feTurbulence` seed。

## 7. 渲染与依赖注意

- 主库 resvg 需 `raster-images` feature（**已启用**）：缺它时内嵌 `<image>` **静默变白**
  （`resvg/src/image.rs` 只打一条 `log::warn!`）；实测同一区域唯一颜色数 6 → 792（cairosvg 817）。
- `--target-width`/`--scale` 未实现（**不做**，见 `../ARCHITECTURE.md` §已定型的决定）；`--auto-fix` 一类的上游文档声明
  而实现里没有的功能，**一律不按文档实现**（按实现取舍，标"待议"）。

## 8. 文字转曲检测（只读，W10）

`src/convert/traced.rs` 只回答"这批输入里**可能**含文字转曲"，**不写回任何结构、不改渲染**。它看的是
**转换前的原始解析树**（`plot-grid` 的 `prepare` 在自动 convert 前调用 `detect_source`；`convert
--report-traced` 也在转换前解析），因为转换后的字形已经变成 `<polygon>`，结构证据会被抹掉。

- **候选组**：不在定义容器内、无 `<text>/<tspan>` 后代、直接子元素全是 `<path>` 且 1–3 个；每条路径闭合、
  展平点数 ≥8、子路径 1–8；组 bbox 高/宽 ∈[0.28,2.5]；有可见填充；非虚线；填充率过高或单路径覆盖画布
  >50% 的实心块被排除（散点标记）。
- **强证据**（任一 ⇒ high）：文本式 id（`text\d*`/`glyph`/…）、组内 `d` 逐字节重复（填充+描边双份的惯用写法）、
  归一化形状指纹重复、`<use href="#glyph-…">` 引用字形定义。
- **中等证据**（≥2 ⇒ medium）：彩色填充 + 白色/无描边、同一基线、同排高度带、字距。全直线段只是 +1 加分，
  **不是门槛**；贝塞尔/圆弧字形同样检出。
- **字体佐证可选**：只有同一文件存在真 `<text>` 且其 `font-family` 在本机可查时，才用该字体的
  cap-height/em 估算字号；找不到就整项跳过，**不硬编码 DejaVu**，也不影响 high/medium。
- **报告**：`convert --report-traced` 打逐候选行 + 每文件 `glyphs: distinct=K …` + 汇总；**从不打印完整
  `d`**。`plot-grid` 默认只把 **high** 聚合为一行 W10（`--traced-text=off` 可静默），`--verbose` 才给逐候选
  详情和两条处置策略。medium 不进默认输出。
- **已知边界**：环形配体标签这类极宽字（aspect 0.16–0.21）会被 bbox 门排除；白填充散点标记会被填充门排除；
  这两类都是**有意偏保守**（宁可漏报，不把普通几何误报成文字）。检测器不做 OCR、不做字形还原、不推断
  字体/字符。

- **实测召回（2026-11-29，`tests/user_tests/raw/pandamap_*`，合并 PR #2 时逐文件复算）**：分母是"组内只有
  `<path>` 的 `text_N` 组"（XML 解析统计），不是"`text_N` 组总数减真 `<text>` 组"，两者不等：

  | 夹具 | 候选组 | 真 `<text>` 组 | 报出 | 组级召回 |
  |---|---|---|---|---|
  | `pandamap_ALB_A.svg` | 32 | 14 | 15 | 15/32 |
  | `pandamap_ALB_B.svg` | 39 | 11 | 24 | 24/39 |
  | `pandamap_ALB_C.svg` | 33 | 10 | 17 | 17/33 |
  | `pandamap_ALB_D.svg` | 23 | 10 | 11 | 11/23 |
  | `pandamap_BACE1_A.svg` | 45 | 13 | 21 | 21/45 |

  **文件级召回 5/5**（每个夹具都打出 W10 行），**真 `<text>` 组误报 0**。引用这几个数字时请用本表——
  PR #2 正文里那组"15/18、21/26"来自一次统计口径错误（把候选组数当成了总数减真文字数）。
