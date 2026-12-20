# svg_grid

是一个**纯rust写的**专门用作组图的库，它设计初衷是在生信领域（但不止于此，任何组图需求都可以尝试），与R和python接轨。

**工作流舒适**：
- 它开箱即用，只需一句话即可让agent组图/出图
- agent打基础，人精调，agent通过skill完成大部分工作，若细节不满意，除了告诉agent外还可以人工调整，svg也是一种适合人编辑的格式

# 为什么用它

R和python的组图很割裂，R的ggplot2系统和python的matplotlib不互通，现实的需求是可能会将两者混合组图，但是这带来一个问题，它们只能各自导出png组图，png在拉伸下变形，而svg格式解决了这一点。

- svg拉伸不变形：在svg_grid里，svg内的文字不会随拉伸而变形，行为很类似于在R里面用各大组图包组图，例如cowplot/patchwork等。
- svg真正实现R/python互通：它可能更有潜力，因为理论上是svg就能组图，不只是局限于R/python。
- svg是位图：那很清晰了。
- svg_grid也可以处理混合场景：例如png+svg混合组图。
- **与agent接轨**：仓库附带一整套出图+组图skill（在 `docs/general-figure-guide/`，不在 release 里，需由 agent 复制进自己的 skill 目录）。并且作者正在尝试优化svg_grid让agent使用它更加节省token更加丝滑，不过作者推荐使用有视觉功能的agent。
- 低占用并且开源：你可能说我用ppt，ps，ai组图，但是这很重，svg_grid是rust，那很轻了。
- 仿照cowplot的丝滑组图体验：作者偏好cowplot的组图逻辑，因此本svg_grid的组图逻辑跟它很接近，本库开发的目的也是尝试弄一个cowplot通用版，因为cowplot只能在R使用（R的grob和ggplot2对象与python不互通）。
- svg适合人工调整：如果agent的图你怎么都不满意，svg本身也适合人工编辑，可以使用inkscape这款免费软件编辑。

# 安装

预编译二进制目前覆盖 **Linux x86_64** 与 **Windows x86_64**。**网络安装脚本**装 `svg_grid` 二进制本身，
并把两个默认风格（`style/assembly/default.md`、`style/draw/default.md`）从 `main` 同步进数据根；
不装 `tests/fixtures` 语料、不装 Arial / Times New Roman 字体（专有字体，不随仓库分发），也**不装 skill**
（skill 在仓库的 `docs/general-figure-guide/`，由使用方的 agent 自己复制，见下一节）。

**Linux x86_64**：

```bash
curl -fsSL https://raw.githubusercontent.com/nihaoWX/svg_grid/main/install.sh | bash
# 默认装到 ~/.local/bin。常用参数：--prefix <dir>、--version v0.1.0、--check、--dry-run
```

**Windows x86_64**（PowerShell）：

```powershell
irm https://raw.githubusercontent.com/nihaoWX/svg_grid/main/install.ps1 | iex
# 默认装到 %LOCALAPPDATA%\Programs\svg_grid，并加入用户 PATH；新开一个终端生效
# 带参数（-Prefix/-Version/-Check/-DryRun）见 docs/install-windows.md 的完整示例
```

macOS 与 arm64 Linux 暂时没有预编译包，请从源码安装（见下）。安装后验证：

```bash
svg_grid --version
```

**从源码安装（开发者）** —— 编译当前仓库、装二进制、同步自检语料、从本机复制字体、同步两个默认风格：

```bash
git clone https://github.com/nihaoWX/svg_grid.git && cd svg_grid
bash scripts/install-from-source.sh
bash scripts/install-from-source.sh --check    # 只读自检：二进制/语料/字体/默认风格
```

再跑一次是幂等的；`--dry-run` 不写任何文件；`--no-styles` 跳过默认风格同步。数据根是用户级的：
Linux/macOS 为 `~/svg_grid/`，Windows 为 `%USERPROFILE%\svg_grid\`，里面有 `fontlib/`（字体）、
`fixtures/`（自检语料）与 `style/{assembly,draw}/`（默认风格与用户风格）。

# 给 agent 的提示词（agent prompt）

把下面这段直接交给你的 agent（它决定了工具能不能真正用起来）：

> 本机需要两样东西才能用 svg_grid 出图：
>
> 1. **`svg_grid` 二进制**。安装脚本已经装好，先用 `svg_grid --version` 验证；如果命令不存在，把
>    `~/.local/bin`（Windows 为 `%LOCALAPPDATA%\Programs\svg_grid`）加入 PATH，或重新运行安装脚本。
>    Windows 安装器会保留你原有 PATH 条目的类型（`REG_SZ`/`REG_EXPAND_SZ`），不会改写别人的条目。
> 2. **`general-figure-guide` skill**。它**不在 release 里**，在仓库的 `docs/general-figure-guide/`
>    （只有 `SKILL.md` + `references/`，自包含，不含开发文档）。请把整个目录复制到你**自己的 harness
>    skill 目录**；具体路径取决于你使用的客户端，例如 CommandCode 是 `~/.commandcode/skills/`，
>    dsh 是 `~/.dsh/skills/`，其他客户端自行决定。复制后先完整阅读 `SKILL.md`，再开始产出图。
>
> 只装二进制不装 skill = 工具等于不存在。

# 怎么用

- 安装见上；**Linux x86_64 / Windows x86_64 用预编译安装脚本，macOS 与 arm64 Linux 从源码安装**
- 然后让 agent 阅读 skill：`docs/general-figure-guide/SKILL.md`（agent 需先按上一节把它复制进自己的
  skill 目录）。或许需要自己调整一下，因为这个 skill 以及 svg_grid 仍在开发
- 命令行入口：`svg_grid --help`（组图 `plot-grid`、方言转换 `convert`、自检 `doctor`）

# 注意事项

- 你会发现这个skill它不止涵盖组图，更像是一个agent自动写手稿+出图+组图的一个工作流之中的一个skill。这一点没有错，因为我懒得修改了，后续打算开源整一套工作流程，让整个文章的分析+写作流程在agent+人的协作模式下丝滑进行。
