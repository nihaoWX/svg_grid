# Current State

- **最近状态（2026-12-20）**：用户更新 `INSTRUCTIONS.md` 与 `tests/user_tests/2026-12-19/README.md`，
  新增/要求：① 输出清除隐藏 `data-panel-box="main"` rect（R68 已完成 `a19ee2f`）；② `style` 子命令 + 安装把
  `default-assembly.md`/`default-draw.md` 同步到数据根 `~/svg_grid/style/{assembly,draw}/`；③ `--plot-margin`
  按百分比（默认四边 1.2%、累积、裸值取默认、显式也按百分比）；④ `<text>` 字号随画布放缩（只缩文字，
  图形/转曲不动）；⑤ 输出三种 `<g>`（`svg_grid-panelN`/`labelsN`/`cellN`）与 XML 缩进；⑥ 白底 rect 保留。
  `docs/nh-figure` 由用户维护、只读。**R1–R75 已入账**（`round-data/R3…R75`）。**R75 已收口**：无 viewBox `<symbol>` 在 `position` 下不再冻结自身字号（跟随 `policy`，与子 text 一致）；verbatim 定义体提前 return 前扫描子 `<text>/<tspan>` 非有限值记 W7（`text.rs::scan_verbatim_body_text`）；`domains.rs::definition_body_is_verbatim` 补 5 条直接单测；`layout.md`/`tag-protocol.md`/`warnings.md` 同步。下一步 R76。
- **主库 `src/`**：纯 SVG 组图器。支持图元 `circle/ellipse/rect/line/polyline/polygon/path/image/text/tspan`
  + `stroke-width` + `rotate(a,x,y)`；布局 cowplot 式（`--height` 可省、`--rel-*` 倍数、省略按面板纵横比、
  `--input none` 垫片、`rel_*` fail-closed）；`--normalize-input-max-side` 归一化；`convert/` 自 R42 起是
  `src/convert/` 模块。**测试 919 项**（558 lib + 79 main + 282 selftest）全绿，`fmt`/`clippy -D warnings` 干净。
- **`doctor` 全量**：**57 pass / 0 fail / 1 skip**（`matplotlib/mathtext` 按 MANIFEST 计 SKIP）。
- **告警 W1–W10**：W1–W6/W9 非致命、默认静音（`--verbose` 展开，退出码与产物字节不变）；W7（值被原文
  保留）与 W10（含文字转曲）默认出声（W10 可 `--traced-text=off` 静默）；**W3 rc=2、W8 rc=3** 不写产物
  （`ARCHITECTURE/warnings.md`）。
- **`src/convert/`**：R `svglite` / matplotlib / `pdftocairo -svg` 可入；`<path>` 出形态决策表、`clipPath`
  矩形化、非等比 `<image>` 烘框、描边显式化、`<defs>` mask/marker/filter 与 pattern 单位语义（R37–R41）；
  D1 已修（≥3 子路径填充 path 展平多轮廓，字形孔不填死）。**文字转曲检测（2026-11-29）**：`traced.rs` 三档
  判据，`convert --report-traced`；`plot-grid` 默认 W10 一行、`--verbose` 逐候选，不改 `data-scale`/产物字节。
- **成品交付前检查**：`scripts/check_deliverable.py`（死白带/外框 2px 墨迹）。**文档**：`docs/nh-figure/`（旧 `general-figure-guide` 已弃用）
  规范源（首选 `02a`、回退 `02b`），两副本 `diff -r` 须为空；`INSTRUCTIONS.md` 用户手写只读；HARNESS 两件套
  = 本文件 + `ARCHITECTURE.md` + `ARCHITECTURE/`，不设 `DECISIONS.md`。**账本**：`pitfalls-manager`，R1–R75，
  `link` 组 L1–L74；锚点 `[tools/svg_grid, monorepo]`。
- **发布/安装**：`v0.2.0` 已发布；`v0.1.0`（`c7246e3`）为旧版；`install.sh`/`install.ps1` 只装预编译二进制；源码安装器
  `scripts/install-from-source.sh` 编译 + 二进制 + 语料 + 字体 + 默认风格（`--no-styles`/`--check`）；网络 `install.sh`/`install.ps1`
  二进制 + 从 main raw 下载两默认风格；两条安装器都不装 skill。
- **git**：独立仓 `tools/svg_grid/.git`，remote `github.com/nihaoWX/svg_grid`；根仓库忽略 `tools/`。

# Completed

（细节在账本与 `ARCHITECTURE.md`，不在此重复。）

- 2026-12-23 **R75 R74 评审收口**：`walk.rs` `is_def` 只对 valid `viewBox` 的 `<symbol>` 进定义体门控（无 viewBox symbol 跟随 `policy`，position 下自身 12→24 与子 text 一致）；`text.rs::scan_verbatim_body_text` 在 9 处 verbatim 早退前扫描子 `<text>/<tspan>` 非有限 `font-size`/`textLength` 记 W7（值原样）；`domains.rs` 补 5 条 `definition_body_is_verbatim` 直接单测；`layout.md` §4、`tag-protocol.md`、`warnings.md` 同步；测试 906→919（tests_r75 5 + compose/r75 3 + domains 5）。
- 2026-12-23 **R74 R73 评审收口**：`walk.rs` `is_def = body || defs::is_definition(element) || element.name == "symbol"`（7 定义标签 + `<symbol>`）；`domains.rs` 新增 `definition_body_is_verbatim`：viewBox pattern/marker/symbol、obb mask/clipPath/gradient、markerUnits=strokeWidth 的 marker 自身 `font-size` 在 xy 下也保持 12；`warnings.md` W7 口径（任何策略、attr/style 两路径）；`groups.rs` 前导零收紧 `[1-9]\d*`；`R73` meta 追加 amend；测试 896→906（`tests_r74` 6 + `groups` 1 + compose/r74 3）。
- 2026-12-22 **R73 R72 评审收口 + 门禁拆分**：`src/transform/walk.rs` `is_def` 覆盖 `<mask>/<clipPath>/<pattern>/<marker>` 本身（`<defs><g><text>` 经 `<use>` 不误伤）；`text.rs` `None` 时仍扫描非有限值记 W7；`groups.rs` 锚定 id 判据 `^svg_grid-(panel|cell|labels)\d+$`；`R72/test.py` 去永真/死循环；`R72`/`R71` meta 追加 amend；`R70` D5 `grown==57`；`src/convert/traced.rs` 拆 8 文件（max 10073 B）。测试 883→896（`tests_r73` 8 + compose/r73 4）。
- 2026-12-22 **R72 输出三种 `<g>` + pretty XML + 组合图复用**：`svg_grid-panelN`（每个真实 panel，空垫片不编号）/`svg_grid-labelsN`（`--labels` 每条 text）/`svg_grid-cellN`（左到右、上到下，空垫格也占号），cell 包 panel 与 labels；输入含 `svg_grid-` 前缀 id 的组合产物复用不重复包（id 唯一）；`dom::serialize` 拆到 `src/serialize.rs`（缩进换行、text 子树 inline、svgz 一致）；并修 R71 评审 P2（`position`/`none` 宿主定义体 text 保持原样，经 `body_policy` 门控）与 P3（`pt/pc/cm/mm/in` 乘且保留后缀、style leading `/* */` 注释、继承 `<g font-size>`）；测试 869→883（`tests_r72` 9 + compose/r72 5）。旧证据 R32/R70/R29/R30 字节断言改语义断言已入账。
- 2026-12-22 **R71 `<text>`/`<tspan>` 字号随面板缩放**：新 `src/transform/text.rs`（`text_scale_factor`：`xy`/`Scale`/`position`→几何平均、`x`→sx、`y`→sy、`none`→不缩；`rewrite_text_lengths` 属性+style、仅无量纲/`px`、相对单位与乱码原样、非有限 W7）；`walk.rs` 全部 text/tspan 调用；`convert` 的 position 包裹因此随之缩放；`circle r`/`stroke-width` 在 position/none 仍不动；NOTE_FONT_SIZE、help、convert hint（159 字符）、tag-protocol/layout §4/warnings/指南两副本同步；R19/R57/R64b/R67/R70b 计数快照、R25 hint 同步。测试 856→869（+13 `tests_r71`）；d1render：xy/position/style/tspan/textLength 修前 xor 519–551→0，`position aniso` 残余 2539/1630（几何平均，诚实残余）。
- 2026-12-21 **R70–R70b `--plot-margin` 画布百分比**：默认每边 1.2%、累积、裸值取默认、显式同比例；
  `--height` 省略时上下边联立求解（`layout.rs:compute_grid`，无解 fail-closed）；`auto_label_top` 贯穿；
  R70b 收尾：空段与负值/错个数 fail-closed 并点名原值（`args_helpers.rs:parse_f32_list_strict`），
  `--label-*`/`--rel-*` 仍 lenient；数字与计数叙事更正；安装器遗留如实登记；issue #9 关闭。840→856。
- 2026-12-20 **R68 清除隐藏面板盒**：产物不再发 `<rect data-panel-box="main">`；面板几何 `geom.rs`
  回退画布盒；`plan.rs` 自动 convert 改协议标记（`has_grid_cells`/`has_data_scale`/老盒兼容）、幂等；
  `convert/pipeline.rs` 兼容去盒/半成品 fail-closed；`self_check.rs` 要求 0 盒；测试 816→822。
- 2026-12-21 **R69 `style` 子命令 + 安装器默认风格**：`src/cli/style.rs`（list/view/frontmatter/rc=2 坏 md 仍列合规项）；
  `install-from-source.sh` 同步/copy 默认风格 + `--no-styles`/`--check`；`install.sh`/`install.ps1` raw 下载 + 临时文件原子写；
  测试 822→840（11 单测 + 7 selftest）；两副本/账本/文档同步。
- 2026-11-29 **文字转曲检测 + W10**：`src/convert/traced.rs`（high/medium、形状聚类、可选 cap-height 佐证）
  与 `convert --report-traced`；`plot-grid` 默认 W10 一行、`--verbose` 逐候选与处置策略、`--traced-text=off`
  静默；原始夹具 15/24/17/11/21；不改渲染与产物字节。测试 789→815。
- 2026-11-25 **R65–R67 非有限值/覆盖率/obb clipPath**：非有限入口 fail-closed（`--check` 与写入模式 rc=1、
  点名属性与值、不产文件）；R19 源码级守卫（每个 `#[test]` 至少一个断言、禁 `#[ignore]`）；R67 `finite::CLASSES`
  补 13 类属性、obb `clipPath` body verbatim。测试 711→772。
- 2026-11-25 **R64 `<use>` 定义跟随引用者域**：`slot_of` 放行定义内带 id 普通元素、`collect` 登记 `use` 边；
  `<symbol viewBox>`/viewBox pattern body 内 `use` 逐字节不变；`<foreignObject>`/`<switch>` fail-closed。701→711。
- 2026-11-24 **R62–R63 内容域第二条轴 + `<ellipse>` + W7 默认可见**：verbatim 定义（pattern/marker viewBox、
  obb contentUnits/mask/filter）出边不传 policy；user space 与 verbatim 共用按域克隆（`--svg-grid-verbatim`）；
  补 `<ellipse>`；`emit` 逐行 `classify`、W7 默认 stderr 263 B。674→701。
- 2026-11-24 **R57–R61 证据卫生 + 滤镜/字号/光源/溢出**：R57 精确用例数 + `temp_path()` 纳秒后缀；R58
  `filters.rs` 按 `primitiveUnits` 门控、各向异性双值、定义体 `font-size` 缩放；R59 `feSpotLight` 位置与
  单轴双值、畸形长度回 rc=0+W7；R60 光源 `z` 用 RMS、obb 不再跳过 lighting；R61 乘积非有限保原文 + W7。
  598→674。
- 2026-11-24 **R55–R56 paint server 共轭 + 字母判据**：R55 `transforms.rs` 按 `T'=S·T·S⁻¹` 共轭
  `patternTransform`/userSpace `gradientTransform`；R56 同属性多 `!important` 取文档序第一个（跟 resvg 0.47）、
  `#rrggbbaa`/`rgba()` 零 alpha、gradient 沿整条 href 链 + 环守卫、`<symbol>` 的 display 与 viewBox 裁剪。
  560→598。
- 2026-11-24 **R47–R54 字符引用/克隆/字母查重/告警码**：R47 `GeneralRef` 用 `quick_xml::escape::unescape`；
  R48 递归收 marker 子树、跳不可见、O(n)；R49 `hoist.rs` + `split_children` `narrow`；R50 `is_xml_char` +
  `decode_reference` 文本/属性/CDATA 同判据 fail-closed；R51 `label_letters.rs`、`normalize_label` 四 ASCII
  空白、`<use>` 实例化；R52 剥 quick-xml 合成偏移、`normalize_label` 迁出 `lib.rs`；R53 `classify` 收集全部
  命中码、短语单一来源；R54 `label_paint.rs`、`style_prop` 剥注释/后声明胜/`!important`、`url(#id)` 零墨、
  继承透明度/线宽、`<symbol>` 经 use、嵌套文本口径。435→560。
- 2026-11-24 **R37–R46 defs/pattern/转换器/字母重号/告警**：prune_defs 与悬空引用、pattern 相位、obb 内容
  逐字保留、viewBox/严格 token、href 继承；R42 `convert/` crate → `src/convert/` 模块；R44 字母唯一性；
  R45 `warnings/codes.rs` 短语表；R46 定义元素按引用者 policy 传递复制（`transform/defs/links/walk/dispatch`）。
  406→435。
- 2026-11-22 **D1–D6（R27–R36）**：字形孔、末行格子尺寸、默认近方形、网格下界校验、`--verbose` 默认静音、
  自动 convert、labels NULL/W3/W8/margin0、W8 回退链与 200 字符错误上限。机制见 `ARCHITECTURE/{layout,warnings,convert}.md`。
- 2026-10-06 **R26–R13**：参数面收敛 + `--plan`、告警 ≤198 字符、I/O 点名文件、Windows 安装面、指南
  `# CORE WORKFLOW`、`tests/selftest/`、`convert`/`doctor` 并为子命令、paint server 丢弃 + W9、rc 分档、字体库。
- 2026-10-06 及更早 **R12–R3**：`DECISIONS.md` 并入 `ARCHITECTURE.md`、指南规范源、HARNESS 归位、>20KB 拆分、
  `src/ink`/`src/path` 拆目录、`<path d>` 宽松化 + W6、W6 越界 + 死白带、组图路线反转。

# In Progress

- 下一轮 R76：等 R75 评审回执（若有 P1/P2 消费）；无则进入交付前全量复核。


# Known Issues

（只留**未决**项；机制见括号里的文件。已解决的不再保留——历史看账本与 git。）

## 对照 `INSTRUCTIONS.md` 的缺口

**D1–D6 + D5b–D5d 全部已修（R27–R36）**；下列为 pre-existing：

1. **滤镜图元与色彩的残余**（R58/R59/R60/R66b）：各向异性 `feImage`（640/127）、`feDisplacementMap`（127，
   采样噪声）、定义体 `font-size`（5880/255，单值无法精确）、`stop-color="currentColor"`（无继承 `color`）。
2. **内容域与图元的残余**：单轴 `data-scale` 配 `rotate`/`stroke` 的 `<ellipse>`/`<circle>` 仍错
   （`920/405261`、`2709/1321221`）⇒ 单轴限制。
3. **`tspan x`/`dy` 重排**（收尾不做）：文档序 ≠ 视觉序，查重按文档拼接 ⇒ 可能误判/漏判；需文本排版引擎。
4. **R19 证据脚本已 `retire --kind deprecated`**：写死旧用例数与历史测试目录，base 上也是红的；"旧证据全绿"
   口径不含 R19。R57 改用例数精确相等、R64b 加默认变异、R65 加源码级断言守卫；仍挡不住"同名抽空/断言挪 helper"。

## 其他未决项

- **安装器遗留（R69 评审，已如实登记）**：shell/ps1 不验 UTF-8 只 ASCII trim、`install.ps1` 未同步
  unreadable 守卫、源码安装器 `cp -f` 非原子、`print!` broken pipe、symlink/FIFO、相对/空白 HOME。
- **两条 mathtext fixture 仍 rc=1 无产物**（pre-existing，base 同样：matplotlib/mathtext、mpl_dialect/failclosed_rotated_mathtext）。
- **两条检查对负载敏感**：`labels::visibility::markers_in_non_rendered_subtrees_do_not_collide` 全量
  `cargo test` 10 次里红过 1 次、`R57/test.py` A 族亦偶发 ⇒ 仍串行跑。
- **嵌套组图累积偏差**（非变形）：A4 目标 1000×1414 拼出 1532.48（+8.4%）；中间步一律 `--plot-margin 0`。
- **无跨格（span/merge）能力**：`nrow/ncol/rel-*/gap` 之外没有 span；"A 占 2×2" 只能嵌套近似。
- **composer 不解析的数值属性**（R65 评审列 30 条）：`rect rx/ry`、`text/tspan dx/dy`、`stroke-dasharray`/`-dashoffset`、
  `pattern width`、`textPath startOffset`、`pathLength`、多数 fe* 数值、`<style>` CSS 规则 ⇒ 非有限值不拒也不告警。
- **W6 的 `left` 是 `0.75em/字符` 上界估算**（高估约 6.4×）、无 `clip-path` 感知、容差 1 px 不加豁免——**待用户裁决**。
- **合成时面板内容不再被面板画布裁剪**：超出面板的元素会渲到成品外边距（可能压相邻面板）；严格复刻需给 cell 补 clip。
- **固定 `--plot-margin` 时"溢出字母带但没出画布"的字母仍被静默裁**（W5 只覆盖"越出画布"）：自行留足。
- **`convert/` 对 RDKit `MolDraw2DSVG` 的结论需重测**（旧记录早于 2026-09-20）；2D 结构式走位图。
- **`<path>` 描边只来自祖先 `<g stroke=…>`** 时多子轮廓仍会描出连接边（两方言 0 例，明确不做，见 `convert.md`）。
- **镜像（负）等比 + 旋转弧**会静默失真（守卫只判 `|sx| ≠ |sy|`）——CLI 不可达，仅登记（`tag-protocol.md` §4）。
- **跨行字号不一致**：逐行按各自格宽归一化 ⇒ 不同行纸面字号不同（S22：5.85/3.96/9.10 pt），`02a` 已写明。
- **无"文字条"能力**（`ggdraw + draw_label`）：标题条需先做成"只有文字的面板"。**复刻图总高 5639 vs 5764
  （2.2%）未 root-cause**。
- **`--rel-heights` 微调行高会纵向拉伸该行面板**（改变格子宽高比 ⇒ 告警）；**垫片 `--input none` 自然纵横比 1:1**。
- **`AlignMode` 未使用**。**版式可读性天花板**：一行 3 面板 + 固定宽 ⇒ 纸面字号 ~3.8 pt。**其他方言未覆盖**
  （fail-closed）。**path 双实现防漂移**（R5）：`src/path/` 与 `src/convert/path.rs` 各一份。
- **两副本指南**：规范源 `tools/svg_grid/docs/general-figure-guide/`；另一副本用 `rsync -a --delete` 覆盖（R10 裁决）。
- **`research/` 两份旧 `DECISIONS.md` 未迁**（各自本地仓库）⇒ **待用户决定**。

# Next Steps

1. **新会话先读 `ARCHITECTURE.md` 与本文件**（历史看 `git log`，细节看账本）。R75 已收口；等 R75 评审回执，之后进入交付前全量复核（919、doctor 57/0/1、verify、两副本 diff -r、用户验收六条）。
2. 后续轮次：R76 交付前全量复核；R77 消费 R75 评审回执（若有）。
3. **每轮走同一条链**：动手前 `query <要改位置> --repo <本工具目录>` → 修 → `record` 入账 → 删驱动报告 →
   有改名/移动/拆分则 `link`。**语义分支先证后写**：先读 `usvg` 与参考渲染器实测（resvg/cairosvg）。
4. **（用户定）** Known Issues 待裁决：W6 容差与嵌套假阳性、RDKit 方言重测、两份旧 `DECISIONS.md`、span 能力。
5. 需要时 root-cause 图级留白差异（S22 的 2.2%）；需要时补"文字条"能力。
