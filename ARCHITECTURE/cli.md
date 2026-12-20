# CLI 契约：参数面、退出码、`--help`、字体目录解析

使用侧的入口只有一条命令；命令面的契约写在这里，**skill 不复述**（只给指针）。

## 子命令与参数面

```
svg_grid plot-grid --input A.svg [...]      # 组图
svg_grid plot-grid --input A.svg [...] --plan
                                            # 只报布局（画布 / 每格尺寸 / s），零写入
svg_grid convert --input PANEL.svg [--output OUT.svg] [--check] [--report] [--force]
                                            # 方言 → 协议格式（R42 起是同一二进制里的模块）
svg_grid doctor [--fixtures <dir>]          # 自检：把 fixture 集整体跑一遍（见 ARCHITECTURE/testing.md）
svg_grid style --list-assembly-style | --list-draw-style
svg_grid style --view-assembly-style <name> | --view-draw-style <name>
                                            # 现场读取数据根里的风格 md（见下 §style）
svg_grid --help | -h                        # 用法，**stdout**，退出 0
svg_grid --version                          # 版本，stdout，退出 0
```

- **同一语义只有一种拼法，不保留未文档化别名**（用户裁决，R26）：`--font_dir`、`--label_colour` 这类型
  下划线写法已从解析器删除，只认 `--help` 里列出的 kebab-case 那一种；任何未登记的写法一律
  `unknown flag "<x>" (run `svg_grid --help` for usage)`、退出 2，**不许**静默接受。
  `src/cli/parse.rs` 的 `FLAGS` 仍保留「正名 + 别名」两列，但**别名列对每个 flag 都是空的**，
  且 `canonical()` **只读正名列**（别名列即便被填也不会被接受，单测 `no_flag_has_an_alias` 锁住它为空）；
  「帮助覆盖全部 flag」的单测直接走这张表。

- **只有一个二进制 `svg_grid`**（用户 2026-10-06 裁决）：`convert` 是**子命令**，不是第二个可执行文件。
  R42 起转换器是主库的模块 `src/convert/`（此前是独立 crate + 独立 `svg_grid_convert` 二进制，已删除）：
  `src/cli/convert.rs` 是薄壳（`svg_grid::convert::cli::run_args_as`），`plot-grid`/`doctor` 走进程内调用。
  `pub mod convert` 是**给 bin 用的内部模块**（bin crate 无法 `pub(crate)` 访问 lib），不是对外 API 承诺。
  ⇒ `doctor` 不需要"找外部 convert 二进制"，那个 `exit 3` 分支早已消失；网络安装器与源码安装器都只装一个
  `svg_grid` 二进制（源码安装器仍会清理旧机器上残留的 `svg_grid_convert` 并报告）。

- 参数**有意保持少**，且每个参数都要么有智能默认、要么是"用户真要改才传"的旋钮；
  文档/skill 里**不再复述**参数语义（`--help` 是唯一权威）。
- 帮助文本必须**覆盖全部 flag**（单测锁死：解析器认识的每个 flag 都要在帮助文本里出现一次）。

## `style`：风格提示词的现场读取（R69）

规格来自 `INSTRUCTIONS.md` 的 `# subcommand style` 与 `docs/nh-figure/references/style.md`。

- **语法**：`svg_grid style` 后**恰好**一个动作 flag：
  `--list-assembly-style`、`--list-draw-style`、`--view-assembly-style <name>`、
  `--view-draw-style <name>`（`--flag value` 用空格分隔；不支持 `--view-...=<name>`）。
  未知 flag、缺少值、同时给多个动作、没有动作都是用法错：stderr 一句话并提示
  `svg_grid --help`，退出 **2**。`-h/--help` 照常优先于一切，打印全局帮助（含本段四个 flag），退出 0。
- **数据根（运行时解析）**：`src/cli/style.rs` 只从 `home::data_root()` 取根；CLI 层不拼编译期路径。
  数据文件在 `<home>/svg_grid/style/assembly/*.md`（assembly）与
  `<home>/svg_grid/style/draw/*.md`（draw），`<home>` 按 `home.rs`：`HOME` → `USERPROFILE`，空值跳过。
  **只认小写 `.md`** 后缀的普通文件（`UPPER.MD` 等忽略；子目录忽略）。
  - `HOME`/`USERPROFILE` 都未设或为相对路径 ⇒ 数据根无法定位：stderr 说明，退出 **3**（配置错），
    **不**读/写 cwd 下的相对 `svg_grid`，更不会 panic。
  - 风格目录不存在或为空 ⇒ 正常空集合：`--list-*` stdout 空、退出 0；`--view-*` 都按"找不到 name"退出 2。
  - 风格目录存在但读不了/不是目录 ⇒ stderr 点名 + `Fix:`，退出 **3**（配置错）。
- **frontmatter 规则**：文件按 UTF-8 读；非法 UTF-8 算不合规。第一行必须**恰好**是 `---`
  （UTF-8 BOM 使其变成 `\u{feff}---`，判不合规）；后续某行恰好是 `---` 时块结束（没有闭合行 ⇒ 不合规）。
  行尾支持 LF 与 CRLF；块内每行按第一个 `:` 切成 `key: value`，key 与 value 两端空白裁剪；
  `name:` 与 `description:` 两个字段**必须出现且非空**（其他 key 忽略，缺行/空值/重复取最后值）。
  正文是闭合 `---` 行之后的剩余内容。问题文案点名文件 + 具体问题 + 一行 `Fix:`。
- **`--list-*`**：stdout 只列每个合规 md 的 `name — description`（一行一条，按 name、再按文件名稳定排序；
  **绝不打印正文**）。遇到本目录里**任意**不合规 md：stderr 逐个点名文件 + 问题 + `Fix:`，并且该次命令
  **退出 2（fail-closed）**；但 stdout 仍列出所有合规项（便于按 INSTRUCTIONS 跑 list 检查格式）。
- **`--view-*`**：在对应目录里按合规文件的 `name` 匹配（多个同名时按文件名序取第一个；合规匹配优先于
  同名坏文件）。命中合规文件 ⇒ stdout **逐字节原样输出整个 md**（含 frontmatter，用 `print!`，不追加
  换行），退出 0。找不到 name ⇒ stderr 点名请求的 name + 可用 name 列表 + `Fix:`，退出 **2**。
  只命中不合规文件（frontmatter 的 `name` 等于请求名，或文件名 stem 等于请求名）⇒ stderr 点名文件 +
  问题 + `Fix:`，退出 **2**。
- **退出码汇总**：0 = 列出/查看成功（含空目录 list）；2 = 用法错、数据目录内有不合规 md（list 仍出合规行）、
  未知 name、view 命中不合规 md；3 = 数据根无法定位、风格目录不可读/不是目录。
- **可注入与单测**：读取/解析函数都接收 `root: &Path`（`parse_md`、`list(kind, root)`、
  `view(kind, name, root)`），单测只用临时目录、不读 `$HOME`；CLI 层只调用 `home::data_root()`。
  `tests/selftest/style/` 用临时 `HOME` 跑真实二进制覆盖逐字节 view、fail-closed list 与空目录。

## `--verbose`：默认静音，按需展开（2026-11-22 用户定）

- **默认只输出必要信息**：报错（含 `--ncol`/`--nrow` 数量不合法这类**用法错**），以及 W7（原样保留的
  数字/几何）和 W10（输入含文字转曲）这两类 `INSTRUCTIONS.md` 明确列出的必要信息。其余 W1–W6/W9 与聚合
  `note:` 一律不打印到 stderr。
- **`--verbose` 才打印**完整告警与行为提示（W1–W10，仍走 stderr、仍非致命、仍不改退出码与产物字节）。
- 理由：agent 每次组图都读 stderr 成本高，正常路径上绝大多数告警并不需要；排查时必须能一键拿全。
- **`--plan` 的 `note:` 行不受影响**：它是 stdout 上的计划契约（告诉调用方要不要先归一化），不是告警。
- **已定（2026-11-22，R31）**：默认仍静音。两类"成品真的会不对"的告警分流处理——W3（给**已带字母**的输入
  再赋**非空**字母）在 D5 升为硬错误；非等比拉伸（Δ）保留告警、`--verbose` 可见（是否算错取决于调用方是否
  故意拉伸，见 `ARCHITECTURE/layout.md` §3）。
- `--verbose` 是**子命令选项**，须跟在子命令后（`svg_grid plot-grid --verbose …`，与 `--plan` 同）；
  布尔 flag 不带值（`--verbose=true` 是未知 flag）。

- **`--traced-text on|off`（默认 `on`）** 只控制 W10：`off` 让转曲提示静默，渲染、退出码和产物字节都不变。
  `--traced-text=off` 与 `--traced-text off` 两种拼法都接受。W10 的判据在 `src/convert/traced.rs`：
  只把 high 置信度当默认必要信息；medium 只进 `--verbose` 的逐候选详情。`--report-traced` 是 `convert`
  子命令上的诊断报告，保留不变。

## `--plot-margin`：画布百分比（R70）

`--plot-margin` 的数值是**画布长宽的百分比**（不是绝对 pt）：左右边 = `W × p/100`，上下边 = `H × p/100`；
默认四边各 `1.2`（1.2 %）。给 1 个值 = 四边同百分比；给 4 个值 = `top,right,bottom,left`，各按对应轴百分比；
`0` 为 0；带 `%` 后缀是用法错（点名 flag 与值），退出 2。percent 值按 `Margins::percent` 转成比例存进
`svg_grid::Margins`（`0.012` = 1.2 %，无绝对 pt 兼容窗）。

- **累积**天然成立：上一次组图留下的边距已是输入图的一部分，本次在最终画布上再按百分比加。
- **裸 flag**（`--plot-margin` 后无值或紧跟另一个 flag）按默认（同省略）处理：不报 missing value，且仍算
  **未显式给**，所以 `--labels` 的自动字母带照常预留。
- **省略 `--height`**：画布高联立求解 `H = top%·H + bottom%·H + row_gaps + 自然行高和` ⇒
  `H = (row_gaps + Σ行自然高)/(1 − top% − bottom%)`；自动字母带时 `top_abs = max(1.2%·H, 字母带)` 与 `H` 联立。
  显式 `--height` 直接用给定 H 算上下百分比。宽度方向 `available_w = W×(1 − left% − right%) − gap·(cols−1)`。
- **fail-closed**：四值必须有限且 ≥ 0；`left+right ≥ 100%`、`top+bottom ≥ 100%` 或剩余可用宽/高 ≤ 0 ⇒
  `InvalidInput`（退 2，英文一句，点名 `--plot-margin` 与百分比值）。
- **doctor** 传 `--plot-margin 0` 且画布 = 面板自然尺寸，保持每格 `s = 1`；固定 24 的旧假设随百分比语义失效。
- **--plan** 与真跑共用同一处 `compute_grid`，`canvas`/`cell` 与真实输出一致（不含新 plan 行）。

## `--plan`：只报布局，零写入（R26）

调用方不再手算「每格多大」：给**与真跑完全相同**的输入/布局参数（`--input/--ncol/--nrow/--rel-*/
--width/--height/--plot-margin/--gap/--normalize-input-max-side/--labels`），加 `--plan` 就打印这张图会怎么排。

- **零写入**：不写文件、不栅格化、不读字体库；与任何输出 flag（`--output`/`--output-svgz`/
  `--output-png`/`--output-avif`）同时给是**用法错**，退出 2（"静默忽略输出"会让调用方以为图已生成）。
- **同一处计算**：`plan_grid()` 与 `plot_grid()` 共用 `lib.rs::prepare()`（读入 → `--normalize-input-max-side`
  → `compute_grid`），`sx/sy` 共用 `geom::cell_scale()`；计划里没有任何第二套布局算术。
- **输出契约**（stdout，英文，确定性，输入顺序；数字用与 SVG 相同的 `format_number`）：

```
canvas <W>x<H>                                          # = 最终输出 svg 的 width/height
#<i> <path>  canvas <w>x<h>  cell <w>x<h>  s=<sx>x<sy>  Δ<percent>
note: …                                                 # 每个输入恰好一行
```

  - `canvas` 是输入**归一化之后**的画布（即运行时真正用的那个）；`cell` 是该输入落进的格子；
    `s` 就是 `cell / canvas`；`Δ = (sx/sy − 1)`，`0.00%` = 未变形（判变形仍以 W2 的 1% 容差）。
  - `note:` 说明该输入**是否需要先归一化**：需要时下一行给出**可直接照抄**的命令
    `svg_grid plot-grid --input <src> --output <src 同级 stem>.cell.svg --width <格宽> --ncol 1 --plot-margin 0 --normalize-input-max-side <格长边>`；
    "需要"的判据就是 W1 的 `SCALE_TOLERANCE`（0.5%），所以计划与真跑的告警不会各说一套。
  - 空位（`--input none` / `--spacer`）打成 `#<i> (blank cell)  cell <w>x<h>`，不报 `s`。
- 退出码沿用分档：参数错 2、输入读不了 1（且**点名文件**，R24）。

## 退出码（分档，别都塞 1）

| 码 | 含义 | 例子 |
|---|---|---|
| 0 | 成功（**可以有非致命告警**；告警不改退出码——用户已裁决不做 `--strict`） | 正常组图 |
| 1 | 运行期失败（IO / 解析 XML 失败 / 栅格化失败 / 内部错误） | 读不到输入文件 |
| 2 | **用法或输入不合法**（参数值越界、未知参数、输入 SVG 结构坏） | `--ncol 0`、`--avif-quality 0`、未知 flag |
| 3 | **配置错**（字体库缺失/为空，属于环境问题） | `fontlib` 空且要出 PNG |

**铁律**：用户输入导致的错误一律 `Result`/`SvgGridError`，**不许** `assert!`/`unwrap()`/panic
（`rc=101` 只会让调用方以为工具本身有 bug）。`main` 不许把错误拍平成一串 `String`。

## `--help` 契约

- `-h/--help` 在**取值之前**被特判：`stdout` 打完整帮助，**退出 0**（不是错误）。
- 未知 flag ⇒ `stderr` 一句话 + 提示 `--help`，退出 **2**。
- 缺少必需项（`--output` 之类）⇒ 一句话 + 提示 `--help`，退出 **2**。
- 帮助文本住独立模块（`src/cli/help.rs`），不塞进 `main.rs`（`main.rs` 只做 `main()` 与委托）。
- `style` 的四个 flag 一样由 `--help` 覆盖（`src/cli/style/tests.rs::help_text_covers_every_style_flag`）。

## 字体目录解析（**不许编译期绝对路径**）

顺序（前一个生效即止）：

1. `--font-dir <dir>`（显式）
2. 环境变量 `SVG_GRID_FONT_DIR`
3. **数据根** `<home>/svg_grid/fontlib`，其中 `<home>` 由 `src/home.rs` 在运行时解析：
   **`HOME` → `USERPROFILE`**（Linux/macOS 只有前者；Windows 原生 shell 只有后者；Git Bash 两者都有，
   取 `HOME`）。空值跳过（`env -i` 里 `HOME=` 不能让数据根变成 `/svg_grid`）。

- 数据根**只有一个实现**（`src/home.rs`），字体（`raster::data_root_font_dir`）与语料（`doctor`）都走它，
  免得两边对"家在哪儿"各有一套判断。
- 代码里**不许出现** `env!("CARGO_MANIFEST_DIR")` 之类把构建机路径烧进二进制的写法
  （判据：`strings <二进制> | grep -F "<构建机绝对路径>"` 必须为空）。
- 仓库内的 `tools/svg_grid/fontlib/` 只存 `README.md` + `setup.sh`（字体文件不入库）；
  `setup.sh [--dir <目标>]`（默认就是数据根）把本机字体复制进去 —— **安装脚本复用同一个脚本**，
  于是"开发时跑的"与"装完跑的"读的是**同一个目录**，不会各读各的。
- **Windows** 用 `install.ps1` 装预编译二进制并加**用户级** `PATH`；需要语料/字体时按 `docs/install-windows.md`
  本机编译 `cargo build --release` 并手动就位（或 Git Bash 里跑 `scripts/install-from-source.sh`）。
  skill 不在任何安装器里，由 agent 按 README“给 agent 的提示词”复制。文本里写数据根一律用 `<home>/svg_grid`，不写死 `~/`。

## 单测要求

- 解析器（`src/cli.rs`）必须有单测：每个 flag 的取值、越界、缺值、未知 flag、`--help`、
  帮助文本覆盖全部 flag、退出码分档。
- 单测不许依赖 cwd（字体目录一律用 `SVG_GRID_FONT_DIR` 或 `--font-dir` 指到临时目录）。
