# 在 Windows 上安装 svg_grid

**一句话**：Windows x86_64 直接跑预编译安装脚本，装 `svg_grid.exe` 并把它加进用户 PATH，同时把两个默认风格
（`style\assembly\default.md`、`style\draw\default.md`）放进数据根；字体和自检语料要另外准备（脚本不碰它们）。
需要自己编译或要数据时，看下面的“从源码安装”。

> 安装脚本装二进制与**两个默认风格**，但**不装** `tests/fixtures`、**不装** Arial / Times New Roman
> （专有字体，不随仓库分发），也**不装 skill**。skill 在仓库的 `docs\general-figure-guide\`，由使用方的
> agent 按 README 的“给 agent 的提示词”一节自己复制。

---

## 1. 快速安装（预编译二进制）

Windows 10/11 x64，PowerShell：

```powershell
irm https://raw.githubusercontent.com/nihaoWX/svg_grid/main/install.ps1 | iex
```

默认装到 `%LOCALAPPDATA%\Programs\svg_grid\svg_grid.exe`，并把该目录追加进**用户** PATH（幂等）；
同时从 `main` 下载两个默认风格到 `%USERPROFILE%\svg_grid\style\{assembly,draw}\default.md`
（若设置了 `HOME`，以 `HOME` 为准，与 `home.rs` 一致）。**重开一个终端**，然后验证：

```powershell
svg_grid --version
# svg_grid 0.1.0
```

常用参数：

```powershell
# 换目录
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/nihaoWX/svg_grid/main/install.ps1))) -Prefix D:\tools\svg_grid
# 指定版本（缺省 v 会自动补）
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/nihaoWX/svg_grid/main/install.ps1))) -Version v0.1.0
# 只检查、不安装：0 = 已安装且最新且默认风格齐备，2 = 未安装/不是最新/风格缺失或不合法，1 = 网络/查询失败
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/nihaoWX/svg_grid/main/install.ps1))) -Check
# 只看二进制与默认风格的下载地址、目标路径，不写文件也不下载
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/nihaoWX/svg_grid/main/install.ps1))) -DryRun
```

安装脚本会先校验 `SHA256SUMS` 里的 SHA256，校验通过后才写文件；失败会打印一行原因和 `Fix:` 提示。

## 2. 数据根与字体（字体必须自己复制）

svg_grid **从不读系统字体**，只读用户级数据根里的 `fontlib\`。数据根按 `HOME` → `USERPROFILE`
解析，即 `%USERPROFILE%\svg_grid\`：

```powershell
New-Item -ItemType Directory -Force "$env:USERPROFILE\svg_grid\fontlib", "$env:USERPROFILE\svg_grid\fixtures" | Out-Null
```

Windows 自带 Arial 与 Times New Roman，但必须**复制**进 `fontlib\`（不是链接、不是指向 `C:\Windows\Fonts`）：

```powershell
$f = "$env:WINDIR\Fonts"
Copy-Item "$f\arial.ttf","$f\arialbd.ttf","$f\ariali.ttf","$f\arialbi.ttf" "$env:USERPROFILE\svg_grid\fontlib\"
Copy-Item "$f\times.ttf","$f\timesbd.ttf","$f\timesi.ttf","$f\timesbi.ttf" "$env:USERPROFILE\svg_grid\fontlib\"

svg_grid plot-grid --list-fonts
# 期望看到： Arial / Times New Roman
```

- 面板内容里的中文/日文如果要用到，把对应字体（例如 `msyh.ttc`、`simsun.ttc`）也复制进来。
- Arial / Times New Roman 是微软授权字体：**不要提交进仓库**（`fontlib\` 里只有 `README.md` 与
  `setup.sh` 入库），release 里也永远不会有它们。
- 用 Git Bash 时它通常会设 `HOME`。请让它等于 `%USERPROFILE%`，否则两个 shell 读到的是两个数据根：
  `setx HOME "%USERPROFILE%"`（或干脆只用 PowerShell / cmd）。

自检语料（可选，`doctor` 要用）：

```powershell
git clone https://github.com/nihaoWX/svg_grid.git
Copy-Item -Recurse -Force .\svg_grid\tests\fixtures\* "$env:USERPROFILE\svg_grid\fixtures\"
svg_grid doctor
# 期望最后一行： summary: 57 pass, 0 fail, 1 skip
```

## 3. 从源码安装（开发者 / 需要数据时）

Windows 上 `scripts/install-from-source.sh` 需要 bash（WSL，或装了 `rsync`/`fontconfig` 的 Git Bash），
它负责编译、装二进制、同步语料、从本机复制字体、同步两个默认风格。Git Bash 通常没有 `rsync`/`fc-match`，可加
`--no-fixtures --no-fonts` 跳过语料与字体（默认风格仍会同步；再加 `--no-styles` 可跳过默认风格），再按第 2 节手动准备数据；
或者直接照下面的 3.1/3.2 手动三步做。

```bash
git clone https://github.com/nihaoWX/svg_grid.git && cd svg_grid
bash scripts/install-from-source.sh
bash scripts/install-from-source.sh --check
```

不想用 bash 就手动三步：

```powershell
# 3.1 编译（首次要联网拉 crate）
cargo build --release

# 3.2 装二进制并加 PATH（重开终端生效）
New-Item -ItemType Directory -Force "$env:LOCALAPPDATA\Programs\svg_grid" | Out-Null
Copy-Item .\target\release\svg_grid.exe "$env:LOCALAPPDATA\Programs\svg_grid\"
$user = [Environment]::GetEnvironmentVariable("Path", "User")
[Environment]::SetEnvironmentVariable("Path", "$user;$env:LOCALAPPDATA\Programs\svg_grid", "User")

# 3.3 字体与语料：见上一节
```

`cargo test --release` 可单独跑（不需要语料/字体）。依赖全是纯 Rust（resvg / ravif / fontdb），
不需要 Python、CUDA、msys2/cygwin。

## 4. skill：安装脚本不装，需要自己复制

组图工作流是一份 skill（仓库的 `docs\general-figure-guide\`：`SKILL.md` + `references\`，自包含，
不含开发文档），它**不在 release 里**，安装脚本也不会碰它。

把整个目录复制到你所用客户端（harness）的 skill 目录；具体路径由客户端决定，例如：

```powershell
# 例 1：CommandCode
$dest = "$env:USERPROFILE\.commandcode\skills\general-figure-guide"
# 例 2：dsh
# $dest = "$env:USERPROFILE\.dsh\skills\general-figure-guide"

New-Item -ItemType Directory -Force $dest | Out-Null
Copy-Item -Recurse -Force .\docs\general-figure-guide\SKILL.md $dest\
Copy-Item -Recurse -Force .\docs\general-figure-guide\references $dest\
```

目录名要和 `SKILL.md` 里的 `name:`（`general-figure-guide`）一致。复制后先读 `SKILL.md`，
再让 agent 出图。完整提示词见 README 的“给 agent 的提示词”一节。

## 5. 验收与常见问题

```powershell
svg_grid --version                                  # 1. 二进制在 PATH 上
svg_grid plot-grid --list-fonts                     # 2. 列出 Arial / Times New Roman
svg_grid doctor                                     # 3. 57 pass / 0 fail / 1 skip
svg_grid plot-grid --input .\tests\fixtures\ggplot2\bars.svg `
                   --output out.svg --png out.png --labels A     # 4. 真出一张，且 out.png 不为空白
```

| 症状 | 原因 / 修法 |
|---|---|
| `irm` 报 TLS / 连接失败 | 先执行 `[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12`，再重试 |
| `... 无法加载，因为在此系统上禁止运行脚本` | 用 `powershell -ExecutionPolicy Bypass -File install.ps1`，或直接 `irm ... \| iex`（不落盘） |
| `svg_grid` 不是内部或外部命令 | PATH 还没生效：重开终端，或执行 `$env:PATH += ";$env:LOCALAPPDATA\Programs\svg_grid"` |
| `link.exe not found`、`LINK : fatal error LNK1181` | 缺 MSVC 链接器：装 Visual Studio Build Tools 的「使用 C++ 的桌面开发」，装完**重开终端** |
| `error: linker \`cc\` not found` | 当前是 GNU 目标：`rustup default stable-x86_64-pc-windows-msvc` |
| `no fonts in ...\svg_grid\fontlib` | 第 2 节没做，或拷到了别的目录；`--font-dir <dir>` 可临时指定 |
| `doctor`：找不到 fixture 目录 | 第 2 节没做；或用 `--fixtures <克隆里的 tests\fixtures>` |
| 图里中文显示成方块 | `fontlib` 里没有中文字体：把 `msyh.ttc` 等复制进去 |
| 路径含中文/空格 | 支持；在 PowerShell 里给带空格的路径加引号即可 |

## 6. 更新

预编译安装：重跑一次 `irm ... | iex` 即可（先 `-Check` 看是否已是最新）。从源码安装：

```powershell
cd <repo>
git pull
cargo build --release
Copy-Item -Force .\target\release\svg_grid.exe "$env:LOCALAPPDATA\Programs\svg_grid\"
# 改了 docs\general-figure-guide\ 就重新执行第 4 节的复制
```
