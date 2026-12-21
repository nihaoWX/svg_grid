# 安装：**网络安装**（预编译二进制）与**源码安装**两条路径

**一句话**：普通用户用根目录的 `install.sh`（Linux x86_64）或 `install.ps1`（Windows x64）装
**预编译二进制 + 两个默认风格**（`style/assembly/default.md`、`style/draw/default.md`，从 `main`
的 raw URL 下载）；需要 `fixtures` 与字体、或要从源码构建的开发者用
`scripts/install-from-source.sh`（二进制 + `fixtures` + 字体 + 两个默认风格）。**两条路径都不装 skill**：
skill 在仓库的 `docs/general-figure-guide/`，由使用方的 agent 自己复制（见 README「给 agent 的提示词」）。

## 两条路径

| 路径 | 入口 | 装什么 | 不装什么 |
|---|---|---|---|
| 网络安装（Linux x86_64） | `curl -fsSL https://raw.githubusercontent.com/nihaoWX/svg_grid/main/install.sh \| bash` | 从最新（或 `--version` 指定）release 下载 `svg_grid`，装进 `--prefix`（默认 `~/.local/bin`）；从 `main` 的 raw URL 下载两个默认风格到 `<home>/svg_grid/style/{assembly,draw}/default.md` | `tests/fixtures/`、`fontlib/`、skill |
| 网络安装（Windows x64） | `irm https://raw.githubusercontent.com/nihaoWX/svg_grid/main/install.ps1 \| iex` | 下载 `svg_grid.exe` 到 `%LOCALAPPDATA%\Programs\svg_grid`，幂等加入**用户级** `PATH`；同样把两个默认风格装进 `<home>\svg_grid\style\{assembly,draw}\default.md`（`<home>` = `Home` 环境变量即 `HOME`，否则 `USERPROFILE`，与 `home.rs` 一致） | 同上 |
| 源码安装（开发者） | `bash scripts/install-from-source.sh` | release 编译本仓 → 二进制 + `fixtures` + 字体（从本机复制）+ 两个默认风格（从仓库 `docs/plot-style-examples/style1/` 复制） | skill |

- 网络安装器**不编译**、不需要 Rust；依赖只有 `curl`、`tar`、`sha256sum`（没有时用 `shasum -a 256`）。
- 网络安装器只支持 **Linux x86_64** 与 **Windows x64**。Linux aarch64 明确报"暂不支持"；macOS
  没有预编译资产，报错并指向源码安装。
- 源码安装器的路径改到 `scripts/` 后**行为不变**：`--prefix`、`--no-fixtures`、`--no-fonts`、
  `--no-build`、`--dry-run`、`--check` 全部保留，并新增 `--no-styles`（跳过默认风格同步/检查）。
- **默认风格的来源**：网络安装器固定从 `main` 下载
  `https://raw.githubusercontent.com/nihaoWX/svg_grid/main/docs/plot-style-examples/style1/default-assembly.md`
  与 `.../default-draw.md`（不进 release 资产）；源码安装器直接复制仓库里的同名文件。
  目录布局是 `<home>/svg_grid/style/assembly/default.md` 与 `.../draw/default.md`（`<home>` 规则同
  `home.rs`：`HOME` → `USERPROFILE`，空值跳过；两者都没设时安装器带 `Fix:` 报错）。

## 发布资产契约（`.github/workflows/release.yml`）

- 触发：push tag `v*`，或 `workflow_dispatch` 手填 tag。发布前必须先过 `cargo test --release` 门。
- **资产名固定、不带版本号**（安装器因此只走 `releases/latest/download/<name>`，不需要 API）：

  | 资产 | 内容 |
  |---|---|
  | `svg_grid-x86_64-linux.tar.gz` | `x86_64-unknown-linux-musl` 静态二进制（`strip` 后），**只有 `svg_grid`** |
  | `svg_grid-x86_64-windows.zip` | `x86_64-pc-windows-msvc` 的 `svg_grid.exe`，**只有它** |
  | `SHA256SUMS` | 上面两个资产的 sha256，`sha256sum` 格式 |

- 发布资产里**没有** `fontlib/`、`tests/fixtures/`、任何 `.ttf`，也**没有 skill**。workflow 在打包后
  显式检查字体文件并失败。
- URL：最新 `https://github.com/nihaoWX/svg_grid/releases/latest/download/<name>`；
  指定版本 `https://github.com/nihaoWX/svg_grid/releases/download/vX.Y.Z/<name>`。
- 发布用 `softprops/action-gh-release@v2`，`make_latest: true`；notes 写清 `svg_grid <ver>`、两个平台、
  两条安装命令。tag 必须与 `Cargo.toml` 的 `version` 一致（当前 `0.1.0` → `v0.1.0`）。

## 网络安装器契约

```
install.sh   [--prefix <dir>] [--version <vX.Y.Z>] [--dry-run] [--check] [--help]
install.ps1  [-Prefix <dir>] [-Version <vX.Y.Z>] [-DryRun] [-Check] [-Help]
```

| 项 | 口径 |
|---|---|
| 默认二进制位置 | Linux `~/.local/bin/svg_grid`；Windows `%LOCALAPPDATA%\Programs\svg_grid\svg_grid.exe` |
| 校验 | 先下载资产与 `SHA256SUMS`，**校验通过才开始写**；不匹配/缺条目 ⇒ 非零退出，**一个已装文件都不动** |
| 幂等 | 重复跑覆盖二进制；Windows 的 `PATH` 已有就不重复加 |
| Windows `PATH` 写入 | 按注册表**原始值**读写：读 `HKCU\Environment\Path` 的未展开串与值类型（`REG_SZ`/`REG_EXPAND_SZ`），写回保留原类型；**禁止** `[Environment]::SetEnvironmentVariable('Path', …)`（恒写 `REG_SZ`，会把别人 PATH 里的 `%USERPROFILE%` 写死）。这是安装器唯一会改用户全局状态的地方，影响面在安装目录之外 |
| `--version` | 装指定 tag（缺 `v` 前缀自动补）；默认 `releases/latest` |
| `--dry-run` | 只打印将下载的 URL 与安装位置（二进制、`SHA256SUMS`、两个默认风格及其目标路径），**零写入、零下载** |
| `--check` | 只读：已装 `svg_grid --version` vs 最新 tag，并检查两个默认风格存在、非空、frontmatter 合规；全满足 rc=0，**未安装、不是最新、任一风格缺失/不合规 rc=2**，查询/运行失败 rc=1；PATH 行只是提示，不影响退出码；风格检查只读本地，不联网 |
| 数据与 skill | **装两个默认风格**（`style/{assembly,draw}/default.md`）；**不装** `fixtures`、字体与 skill；结束语明确说明并指向 `docs/general-figure-guide/`、README 提示词，以及源码安装 |
| 风格校验 | 下载两个风格到临时目录（与 release 资产同一临时目录），做 frontmatter 结构检查：首行 `---`、闭合 `---`、非空 `name:`/`description:`（ASCII 空白 trim，不做 UTF-8 校验）；完整 UTF-8 + Unicode trim 契约由 `svg_grid style --list-*` 承担，两者对非法 UTF-8/Unicode-空白-only 的差异已登记（R69 评审 P1-2）；**全部通过后才写任何文件**；不合格/下载失败 ⇒ 非零退出带 `Fix:`，已装二进制与已有风格文件都原样保留。写入用同目录临时文件 + `mv`/`Move-Item` 原子替换，失败不破坏旧文件 |
| 失败 | 英文一句话 + `Fix:`；非零退出 |

### Windows `PATH` 写入契约（#4）

- 读**原始串**：`RegistryKey.GetValue('Path', $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)`。
  不能用 `Registry.GetValue` 或 `Get-ItemProperty`——它们默认展开 `REG_EXPAND_SZ`，会把别人 PATH 里的
  `%USERPROFILE%`/`%LOCALAPPDATA%` 变成字面路径（即使随后保留了类型，展开也已发生）。
- 读**原始类型**：`GetValueKind('Path')`；写回用
  `[Microsoft.Win32.Registry]::SetValue('HKEY_CURRENT_USER\Environment', 'Path', $newPath, $kind)`，
  `REG_SZ` 仍是 `REG_SZ`，`REG_EXPAND_SZ` 仍是 `REG_EXPAND_SZ`；值不存在时才默认 `ExpandString`。
- 已有条目的去重/追加逻辑不变；比较时用原始串，**不展开**任何已有条目。
- 这是安装器**唯一**会改用户全局状态的操作；写坏的影响面在安装目录之外。静态守卫在
  `tests/test-install-release.sh`，真机类型保全实验由操作者在 Windows PowerShell 5.1 完成。

### 安装器与二进制的版本语义

- `install.sh` / `install.ps1` **不在 release 资产里**；安装命令固定从 `main` 的 raw URL 取
  （`https://raw.githubusercontent.com/nihaoWX/svg_grid/main/...`）。因此安装器修好后**立即对所有人生效**，
  不需要重发 release。
- **二进制资产跟 tag 走**：`v0.1.0` 的资产只由该 tag 指向的 commit 在 CI 构建（workflow 的 checkout 用
  `${{ inputs.tag || github.ref }}`）。
- 所以 `git checkout v0.1.0` 拿到的 `install.ps1` 可能比 `main` 旧，这是**预期行为**，不是 bug；
  修安装器只需要改 `main`，不要去"修"旧 tag 里的副本。

## 源码安装器契约（`scripts/install-from-source.sh`）

```
scripts/install-from-source.sh [--prefix <dir>] [--no-fixtures] [--no-styles]
                               [--no-fonts] [--no-build] [--dry-run] [--check] [--help]
```

| 步骤 | 做什么 | 判据 |
|---|---|---|
| 1. 编译 | `cargo build --release --offline`（单 crate；转换器是模块 `src/convert/`） | `target/release/svg_grid` 存在 |
| 2. 装二进制 | 复制 **`svg_grid` 一个**二进制到 `<prefix>`（默认 `~/.local/bin`），`chmod +x`，同名覆盖；顺带删掉旧的 `svg_grid_convert` 并说明 | `command -v svg_grid` 有输出 |
| 3. 装语料 | `rsync -a --delete tests/fixtures/ ~/svg_grid/fixtures/` | 数据根里有语料；`--check` 要求 `.svg` 数 > 0 |
| 4. 装字体 | `fontlib/setup.sh --dir ~/svg_grid/fontlib`（从**本机**复制 Arial / Times New Roman） | 数据根里有对应 face；`--check` 要求 face 数 > 0 |
| 5. 装默认风格 | `mkdir -p ~/svg_grid/style/{assembly,draw}` 后 `cp -f docs/plot-style-examples/style1/default-assembly.md → ~/svg_grid/style/assembly/default.md`、`default-draw.md → ~/svg_grid/style/draw/default.md`（覆盖式，幂等） | 两个文件存在、非空、frontmatter 合规（首行 `---`、闭合 `---`、非空 `name:`/`description:`，shell 纯读校验，不执行任何二进制；只做 frontmatter 结构检查，ASCII 空白 trim、不做 UTF-8 校验——完整 UTF-8 + Unicode trim 契约由 `svg_grid style --list-*` 承担，差异见 R69 评审 P1-2）；`--check` 不合规就 `FAIL:` + `fix:` 并 `exit 2`；`--no-styles` 跳过本步与检查 |
| 6. 报告 | 版本、二进制位置、语料几条、字体几个、`styles: ...` 一行、`<prefix>` 是否在 `PATH` 里 | 英文、一行一条 |

- **幂等**；`--dry-run` 零写入（打印风格复制计划）；`--check` 只读，二进制缺失/不可执行/与构建产物不一致、
  语料为空、字体为空、默认风格缺失/为空/frontmatter 不合规都 `exit 2` 并给 `fix:`；`--no-fixtures` /
  `--no-styles` / `--no-fonts` 各自只跳过对应步骤与检查。
- **不许** `sudo`；除 `<prefix>` 与 `~/svg_grid/` 外不写别处。
- 不动 skill（见下）。

## 每次开发结束后

**改完代码 → `bash scripts/install-from-source.sh` → 才去用装着的 `svg_grid`。** 装的是副本，不重装就会
"改了没生效"；`--check` 用 sha256 比装着的二进制与 `target/release/svg_grid`。改完 guide 则按 README
的提示词重新复制 skill（安装器不管它）。

## 为什么字体、语料与 skill 不随 release 分发

- **字体**：Arial / Times New Roman 是**微软专有字体**，随公开 release 分发属许可违规；仓库
  `.gitignore` 也只让 `fontlib/README.md` 与 `setup.sh` 入库。因此发布资产**不含任何 `.ttf`**，
  网络安装器明确不装字体，源码安装器只是从**本机**复制（Windows 按 `docs/install-windows.md`
  从 `C:\Windows\Fonts` 复制）。
- **语料**：`tests/fixtures/` 是自检语料，不是运行必需品；`doctor` 支持 `--fixtures` /
  `$SVG_GRID_FIXTURES`，所以网络安装不带它；需要时从源码安装或手动复制。
- **默认风格**：两个默认风格 md 是运行期数据而不是 release 资产；网络安装器从 `main` 的 raw URL
  下载它们（与安装器自身同源，修完立即生效，不需要重发 release），源码安装器从仓库复制；发布资产里
  仍然只有二进制。
- **skill**：`general-figure-guide` 是使用侧成品（`SKILL.md` + `references/`，自包含），由 agent
  复制进**它自己的** harness skill 目录才生效。二进制与 skill 缺一不可——只装二进制时，别的会话
  根本发现不了这套组图工作流；因此 README 的「给 agent 的提示词」把"两样都要"写死。

## 与 skill 的关系

使用侧 agent 只读它自己 harness 里的 `SKILL.md` + `references/`，**不读**本文件（也不读
`ARCHITECTURE*/`、`PROGRESS.md`）。本文件只规定"装什么、从哪装、怎么验"。
