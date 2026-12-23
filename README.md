# svg_grid

是一个**纯rust写的**专门用作组图的库，它设计初衷是在生信领域（但不止于此，任何组图需求都可以尝试），与R和python接轨。

**工作流舒适**：
- 它开箱即用，只需一句话即可让agent组图/出图
- agent打基础，人精调，agent通过skill完成大部分工作，若细节不满意，除了告诉agent外还可以人工调整，svg也是一种适合人编辑的格式

# 用起来很简单

核心就是调图/出图/组图：直接跟agent说用`nh-figure` + 你要干嘛，它会懂的，然后你可以等待结果了，因为skill内部已经写好，用起来就是这么简单。

绘图和组图的风格: 我们内置了一些风格，agent在默认状态下会遵循这些风格，当然你也可以自定义风格然后储存起来，直接和你的agent说就可以了。

# 为什么用它

R和python的组图很割裂，R的ggplot2系统和python的matplotlib不互通，现实的需求是可能会将两者混合组图，但是这带来一个问题，它们只能各自导出png组图，png在拉伸下变形，而svg格式解决了这一点。

- svg拉伸不变形：在svg_grid里，svg内的文字不会随拉伸而变形，行为很类似于在R里面用各大组图包组图，例如cowplot/patchwork等。
- svg真正实现R/python互通：它可能更有潜力，因为理论上是svg就能组图，不只是局限于R/python。
- svg是位图：那很清晰了。
- svg_grid也可以处理混合场景：例如png+svg混合组图。
- **与agent接轨**：仓库附带一整套出图+组图skill（在 `docs/nh-figure/`，不在 release 里，需由 agent 复制进自己的 skill 目录）。并且作者正在尝试优化svg_grid让agent使用它更加节省token更加丝滑，不过作者推荐使用有视觉功能的agent。
- 低占用并且开源：你可能说我用ppt，ps，ai组图，但是这很重，svg_grid是rust，那很轻了。
- 仿照cowplot的丝滑组图体验：作者偏好cowplot的组图逻辑，因此本svg_grid的组图逻辑跟它很接近，本库开发的目的也是尝试弄一个cowplot通用版，因为cowplot只能在R使用（R的grob和ggplot2对象与python不互通）。
- svg适合人工调整：如果agent的图你怎么都不满意，svg本身也适合人工编辑，可以使用inkscape这款免费软件编辑。

# 安装二进制（不含本仓库附带的skill）

预编译二进制目前覆盖 **Linux x86_64** 与 **Windows x86_64**。**网络安装脚本**装 `svg_grid` 二进制本身，
并把两个默认风格（`style/assembly/default.md`、`style/draw/default.md`）从 `main` 同步进数据根；
不装 `tests/fixtures` 语料、不装 Arial / Times New Roman 字体（专有字体，不随仓库分发），也**不装 skill**

**Linux x86_64**：

```bash
curl -fsSL https://raw.githubusercontent.com/nihaoWX/svg_grid/main/install.sh | bash
# 默认装到 ~/.local/bin。常用参数：--prefix <dir>、--version v0.2.0、--check、--dry-run
```

**Windows x86_64**（PowerShell）：

```powershell
irm https://raw.githubusercontent.com/nihaoWX/svg_grid/main/install.ps1 | iex
# 默认装到 %LOCALAPPDATA%\Programs\svg_grid，并加入用户 PATH；新开一个终端生效
# 数据根 Linux/macOS 为 ~/svg_grid/，Windows 为 %USERPROFILE%\svg_grid\
# 带参数（-Prefix/-Version/-Check/-DryRun）见 [docs/install-windows.md](docs/install-windows.md) 的完整示例
```

# 让你的agent安装skill

把下面这段直接交给你的 agent（它决定了工具能不能真正用起来）：

```
- 1. **`svg_grid` 二进制**。安装脚本已经装好，先用 `svg_grid --version` 验证；如果命令不存在，把`~/.local/bin`（Windows 为 `%LOCALAPPDATA%\Programs\svg_grid`）加入 PATH，或重新运行安装脚本。Windows 安装器会保留你原有 PATH 条目的类型（`REG_SZ`/`REG_EXPAND_SZ`），不会改写别人的条目。
- 2. **`nh-figure` skill**。它**不在 release 里**，在仓库的 `docs/nh-figure/` (只有 `SKILL.md` + `references/`，自包含，不含开发文档）。请把整个目录安装到你**自己的 harness. 只装二进制不装 skill = 工具等于不存在。
```

# 注意事项

- 你会发现这个skill它不止涵盖组图，更像是一个agent自动写手稿+出图+组图的一个工作流之中的一个skill。这一点没有错，因为我懒得修改了，后续打算开源整一套工作流程，让整个文章的分析+写作流程在agent+人的协作模式下丝滑进行。
