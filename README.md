# 可乐饼清理大师（Czkawka / Krokiet 汉化可视化优化版）

> 本项目开源自 **[qarmin/czkawka](https://github.com/qarmin/czkawka)（Krokiet v12.0.2）**，是在原版 Rust 极速扫描引擎基础上打造的第三方中文可视化与交互优化版（**Krokiet忙人蛋蛋哥优化版**）。

原版 Czkawka / Krokiet 扫描速度极快、算法精准、功能完备，但在 Windows 日常使用中存在纯图标看不懂、需要逐个点击才能预览图片、视频/HEIC 无法直接预览、高亮与勾选分离、不支持鼠标框选拖选、打开父文件夹不能定位文件等“西式工具”交互痛点。本优化版完整保留底层 Rust 扫描引擎的 14 项核心能力，全面重塑了桌面端可视化与操作体验。

---

## 快速下载与使用

1. 前往本仓库右侧的 **[Releases](../../releases)** 页面，下载免安装单文件 **`可乐饼清理大师.exe`**。
2. 直接双击运行（内置 `femtovg_wgpu` 硬件加速 + `winit_software` 软件渲染自动兜底，零外部 DLL 依赖）。
3. 首次运行会自动以全新空白状态初始化配置（发布包已做完整路径脱敏处理，不含任何构建机路径或历史使用痕迹）。

> **关于「相似视频」功能**：若电脑已通过 WinGet / Scoop 安装了 FFmpeg，或将 `ffmpeg.exe` 与 `ffprobe.exe` 放在 `可乐饼清理大师.exe` 同级目录（或同级 `ffmpeg/` 子目录）中，软件启动时会自动识别，无需手动配置系统环境变量。

---

## 核心优化亮点

- **深邃未来感视觉与交互重塑（Deep Futuristic Obsidian + Electric Teal）**
  - 采用曜石深蓝画布（`#090d16`）、多层悬浮卡片、细线描边与电光青（`#2ce6b8`）高能主按钮体系，并同步 Windows 11 原生 DWM 深色标题栏（同时完整保留浅色主题配色切换）。
  - 顶部采用分段胶囊视图切换栏 + 实时勾选总数发光徽章，底部采用单行 HUD 状态栏，弹窗与右键菜单全面统一定制风格。
- **全界面中文化与悬浮提示（告别纯图标盲猜）**
  - 为侧边栏（全局设置、扫描参数、关于软件）、底部操作栏（扫描目录、日志信息）、路径管理栏（+ 文件夹、+ 文件、手动输入、移除）以及图片对比页的所有纯图标按钮全部补全直观中文标签。
  - 鼠标悬停在任意操作按钮上时自动弹出悬浮提示气泡（Tooltip），清晰解释每个功能的用途与风险（如优先推荐“移至回收站”、警示“永久删除”不可恢复）。
- **全程可视化：图文列表 + 大图画廊（滚动防跳顶） + 视频/HEIC 原生缩略图**
  - 顶部一键切换 **图文列表（默认） / 大图画廊 / 紧凑列表** 三种视图。
  - 图文列表每行直接内嵌缩略图；大图画廊以自适应多列大卡片铺满展示，左上角带矢量高对比勾选框、右上角带大小/相似度徽章；已修复下滑浏览并勾选/点击预览时自动回跳顶部的缺陷，切换预览列宽后依然精准锁定当前选中卡片位置。
  - 接入 Windows 原生 Shell 缩略图接口，不仅支持 `JPG/PNG/WEBP/GIF` 等常见图片，还直接支持 **`.MOV` / `.MP4` / `.MKV` 等视频封面** 以及 **`.HEIC` / `.RAW` / `.PDF`** 等格式，右侧高清大图预览同样覆盖全部 14 个工具页。
- **符合 Windows 直觉的鼠标拖选与批量多选**
  - **按住左键拖动拉框**：在图文列表、紧凑列表和**大图画廊**中均可实时拉出青色选择框，松手直接批量勾选框内所有文件。
  - **`Alt + 左键拖选`**：拉出红色选择框，松手批量取消勾选。
  - **`Ctrl + 左键点击`**：多选切换单项勾选；**`Shift + 左键点击`**：连续范围批量勾选；**`Esc`**：一键清空当前勾选。
  - **分组快捷操作**：在重复文件、相似图片等分组标题栏直接提供 **“保留首项选其余”** 与 **“全选本组”** 一键按钮，并实时展示已勾选总数徽章。
- **Windows 日常交互深度打磨 & 无损大幅瘦身**
  - 右键 **“打开父文件夹”** 及预览区 **“打开目录”** 升级为三段式精准定位引擎：路径规范化 + 父子 PIDL 拆分调用 `SHOpenFolderAndSelectItems(parent, 1, &child)` + `IShellWindows`/`IShellView::SelectItem` 异步强选加固，兼容含逗号文件名、长路径、损坏符号链接及 Windows 11 大目录/桌面/下载文件夹。
  - 右上角常驻固定 **“后退”** 按钮，从关于/设置/扫描参数/预览/画廊逐层顺畅退回，默认窗口尺寸调整为 `1180×700` 以适配各类高分屏缩放而不被任务栏遮挡。
  - 第一档无损体积优化（保留全部 14 项工具、GPU/软件双后端及 `panic = "unwind"` 损坏文件防崩溃保护）：通过 `lto = "fat"` + `codegen-units = 1` + 全局 `opt-level = "z"` + 核心算子 `opt-level = 3` + 链接段裁剪，单文件 EXE 体积由 **`87.28 MB` 降至 `39.73 MB`（-54.5%）**，便携 ZIP 仅 **`16.53 MB`**，并提供 GitHub Actions MSVC + Inno Setup LZMA2 安装包构建流水线（预计 **`~12 MB`**）。

---

## 实战优化经验与工程踩坑总结

以下是本次基于 Rust + Slint 对 Czkawka / Krokiet 进行二次开发与深度优化的真实工程经验，供同样希望定制桌面清理工具或学习 Slint 实战的开发者参考：

### 1. 架构取舍：坚守 Rust 原生核心，只重构前端交互
Czkawka 之所以比同类工具快一个数量级，核心在于 `czkawka_core` 的 Rust 多线程并行扫描、BLAKE3/CRC32 校验、感知哈希与 SIMD 加速。相比用 Python 等脚本语言另起炉灶重写（扫描速度可能下降 10～50 倍且极易丢失边界处理），直接在原版 Slint 前端 + Rust 胶水层改造既能 100% 保留全部 14 个工具与缓存机制，又能产出启动极快的单文件 `.exe`。

### 2. 全媒体可视化：Windows 原生 `IShellItemImageFactory` + 异步分批缓存
静态图片解码库无法直接预览 `.MOV`/`.MP4` 视频和苹果 `.HEIC` 照片，若硬塞进 FFmpeg/libheif 静态库又会让编译和体积失控。
- **经验方案**：在 Windows 端通过零外部依赖的 Win32 COM FFI 调用 `SHCreateItemFromParsingName` + `IShellItemImageFactory::GetImage`，直接复用 Windows 资源管理器自身的缩略图服务，秒出 `.MOV`/`.MP4`/`.HEIC`/`.PDF` 的真实画面。
- **关键避坑**：
  1. `SHCreateItemFromParsingName` 必须传入反斜杠 `\` 规范路径，混用 `/` 会直接失败；
  2. GDI `GetDIBits` 导出某些视频封面 32bpp DIB 时，Alpha 通道可能全为 `0`，直接交给 Slint 渲染会变全透明空白——必须在 BGRA→RGBA 转换时检测全零 Alpha 并补回 `255`；
  3. 绝不能在 UI 线程解码或把上万张图一口气塞进内存：采用后台线程 + `generation` 代次防串行 + 每批 6～8 张回填 UI + 1600 张上限的线程局部缓存，并在 `ActiveTab::set_tool_model` 统一入口自动命中缓存恢复缩略图，排序/删除后零闪烁。

### 3. 万级条目的多列画廊与双向矩形框选（Rubber-Band）
- **性能铁律**：Slint 中切忌用 `ScrollView` + `for` 渲染成百上千条结果，必须使用自带虚拟滚动优化的 **`ListView`**。
- **零同步 Bug 的画廊映射**：不额外维护第二份画廊数据模型，而是根据窗口宽度动态计算列数 `cols`，外层 `ListView` 按 `ceil(len / cols)` 渲染行，内层按 `row * cols + col` 直接索引原始 `SingleMainListModel`，这样排序、删除、勾选、缩略图异步回填全部天然实时联动。
- **无侵入鼠标拖选**：利用 Slint `TouchArea` 按下捕获后在移动期间持续回报相对坐标的特性，将行/卡片坐标换算到容器可视区，移动超过 `6px` 进入拉框模式并绘制半透明蓝/红选择框，松手一次性调用 Rust 批量更新勾选状态与计数器——完全不破坏滚轮滚动、双击打开与右键菜单。

### 4. Slint 多页面扩展导致的 Windows 1MB 主线程栈溢出（`0xC00000FD`）
Krokiet 主窗口内嵌了 14 个独立的 `SelectableTableView` 实例。当我们为每个表格同时加入图文列表与画廊视图后，Release 版本在 Windows 上启动瞬间以 `0xC00000FD`（`STATUS_STACK_OVERFLOW`）闪退，但单元测试全部通过。
- **根因**：Windows 可执行文件默认主线程栈仅 1MB，14 份复杂 UI 组件树同时在栈上初始化超出了默认栈上限。
- **解决**：在最终链接阶段传入 `-C link-arg=-Wl,--stack,16777216` 将主线程栈扩大至 16MB，彻底根治启动溢出。

### 5. Slint UI 与 Windows 桌面体验的“最后一公里”细节
- **精准定位文件**：用 Win32 原生 `ILCreateFromPathW` + `SHOpenFolderAndSelectItems` 替代普通 `open::that(parent)`，右键打开父文件夹即可自动滚动高亮选中目标文件且能复用已打开的窗口（并保留 `explorer.exe /select` 与打开父目录两级兜底）。
- **自动识别 FFmpeg**：Windows 用户通过 WinGet 安装 FFmpeg 后，GUI 进程常因 `PATH` 未刷新或链接缺失报“找不到 FFmpeg”。在 `main()` 最开头单线程阶段自动探测程序同级目录、`WinGet\Packages\*FFmpeg*\**\bin`、`Scoop` 等位置并前置注入进程 `PATH`，即可让相似视频和视频优化器开箱即用。
- **Slint 布局与状态细节踩坑**：
  - `HorizontalLayout` 同时设置 `alignment: start` 和子项 `horizontal-stretch: 1.0` 会导致弹性失效、右侧按钮随文字长度乱跳——去掉 `alignment: start` 即可让右上角按钮纹丝不动；
  - 按钮点击后若自身被隐藏或禁用（如“扫描”切换为“停止”），不会触发普通鼠标移出事件，需在 `clicked` 与 `enabled` 变化时主动清零悬浮气泡；
  - Fluent (`i18n-embed`) 翻译文件里把某个 key 置空会触发回退到其他语言（如 `zh-TW`），不需要显示的文案应直接从 `.slint` 移除节点；
  - `if` 条件块内的 Slint 元素 `id` 不能从外部函数访问，需要跨函数引用 `viewport-y` 时应使用 `visible` 控制而非 `if` 条件挂载。

### 6. 开源分发时的二进制隐私脱敏
Rust 默认会在编译产物（panic 路径、依赖库源码位置）中写入完整的宿主机目录路径（如 `C:\Users\<用户名>\...`）。在对外发布 Release EXE 前，务必加上 `--remap-path-prefix` 将项目目录、`.cargo`、`.rustup` 与用户目录全部重映射为虚拟路径，并配合 `-C debuginfo=0 -C strip=symbols` 既减小体积又确保二进制中 **0 条本机路径残留**。

---

## 快捷键速查

| 操作 | 效果 |
| --- | --- |
| 左键按住拖动 | 拉出蓝色选择框，松手批量勾选框内文件 |
| `Alt` + 左键按住拖动 | 拉出红色选择框，松手批量取消勾选 |
| `Ctrl` + 左键点击 | 切换单个文件的勾选状态 |
| `Shift` + 左键点击 | 连续批量勾选锚点到当前项之间的所有文件 |
| 空格键 (`Space`) | 翻转当前焦点选中项的勾选状态 |
| `Ctrl + A` | 全选焦点行 |
| `Esc` | 一键清空当前页面的所有勾选 |
| 双击文件 / `Enter` | 使用系统默认程序打开文件 |
| 右键 → 打开父文件夹 | 打开资源管理器并高亮定位到该文件 |

---

## 本地编译参考（Windows）

需要 Rust `1.94.1` 及以上工具链：

```powershell
# 编译第一档无损瘦身 Release 版本（WGPU 硬件加速 + 软件渲染兜底 + 16MB 主线程栈 + 段裁剪）
$env:RUSTFLAGS = "-C debuginfo=0 -C strip=symbols -C link-arg=-Wl,--stack,16777216 -C link-arg=-Wl,--gc-sections"
cargo build -p krokiet --release --bin krokiet --no-default-features --features "femtovg_wgpu,winit_software"
```

如需构建含 Inno Setup LZMA2 安装包（`Setup.exe`）与 MSVC `/OPT:ICF` 优化的发布版，可直接通过仓库内置的 `.github/workflows/release-windows.yml` 在 GitHub Actions 自动编译发布。

---

## 版权与开源协议声明

本项目基于开源项目 **[qarmin/czkawka](https://github.com/qarmin/czkawka)** **v12.0.2** 修改而来，属于第三方社区优化版本（与原作者无官方关联；使用本修改版遇到界面或交互问题请在本仓库提交 Issue，勿向原仓库反馈）。

- **原项目作者**：Rafał Mikrut（`Copyright (c) 2020-2026 Rafał Mikrut`）
- **开源协议**：
  - 应用程序整体及修改后的完整源码遵循 **[GNU GPL v3.0](krokiet/LICENSE_GPL_APP)** 开源（因依赖 Slint 开源版）；
  - 核心代码部分适用 **[MIT License](krokiet/LICENSE_MIT_CODE)**；
  - 沿用的原版功能图标与提示音频素材归原作者所有，适用 **[CC BY 4.0](krokiet/LICENSE_CC_BY_4_ICONS)** 许可。
- 原仓库完整英文说明保留于 [README_UPSTREAM.md](README_UPSTREAM.md)。
