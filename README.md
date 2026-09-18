# 摸读 moread

摸读（moread），又可称之为more read。

是一款面向 Windows 的轻量级、免安装 EPUB / TXT 阅读器。程序使用 Rust、Win32、DirectWrite、Direct2D 与 WIC 实现，正式版为单个可执行文件，无需另外安装运行库。

## 功能

- 阅读 EPUB 与 TXT，连续显示整本书并支持章节跳转。
- 显示 EPUB 封面、正文插图和多级目录。
- 保留 EPUB 粗体、斜体、下划线、删除线、上下标和内部链接等行内语义。
- 自动识别脚注引用，在正文范围内弹出脚注内容而不离开阅读位置。
- 后台预排版整本书并缓存段落高度，使章节、书签和恢复位置保持准确。
- 调整字体、字号、行距、段距、四周边距、首行缩进及空行压缩。
- 自定义文字颜色和背景颜色，支持全局屏幕取色。
- 自动恢复上次打开的书籍、阅读位置、窗口位置、窗口大小和界面状态。
- 统计本次、今日、本周、本月、本年以及当前书籍的阅读时长。
- 仅在窗口可见、位于前台且近期存在阅读操作时累计阅读时间。
- 支持批注、划线、复制、书签、批注悬浮提示及书签菜单跳转。
- 提供可搜索的批注管理窗口，可跳转、修改、删除、导入及导出批注。
- 生成离线 HTML 阅读报告，包括年度阅读热力图和按书籍整理的时长、批注与书签。
- 支持托盘常驻、无边框阅读、隐藏任务栏图标和左右键同时按下隐藏窗口。
- 支持使用 F11 在当前显示器进入或退出全屏阅读。

## 快捷键

| 快捷键 | 功能 |
| --- | --- |
| `F9` | 开启或关闭批注模式 |
| `F10` | 显示或隐藏侧边目录 |
| `F11` | 进入或退出全屏阅读 |
| `F12` | 显示或隐藏边框与导航栏 |
| `Esc` | 隐藏阅读窗口（需在设置中启用） |
| `Ctrl + O` | 打开书籍 |
| `↑` / `↓` | 滚动正文 |
| `←` / `→` | 向前或向后翻动正文 |
| `Ctrl + ←` / `Ctrl + →` | 上一章或下一章 |
| `Ctrl + +` / `Ctrl + -` | 放大或缩小正文字体 |

## 批注与书签

按 `F9` 进入批注模式后，可以拖动选择正文：

- 选择支持跨段落，选中内容可包含多个段落。
- 右键选择“批注”，填写内容后确认；已批注文字会显示下划线，鼠标悬停时显示批注内容。
- 在批注文字上右键可以删除批注。
- “批注”菜单中的“批注管理”可以按章节、原文或批注内容搜索，并支持跳转、修改和删除。
- 批注可导出为 Markdown、HTML 和 JSON，也可以从 JSON 导回当前书籍。
- 对选中文字右键选择“书签”，可以为该位置创建书签。

非批注模式下正文不可选择。此时可以通过导航栏的“书签 → 添加书签”记录当前位置。打开“书签”菜单可查看书签摘要和阅读百分比；右键某个书签可将其删除。

## 阅读报告

选择“统计 → 查看阅读报告”，程序会根据当前持久化数据重新生成并打开：

`backend/moread-reading-report.html`

报告包含：

- 最近一年按月份排列的每日阅读热力图。
- 周一、周三、周五纵轴标记。
- 5 分钟以内的短时阅读，以及每半小时递增的蓝色色阶；4 小时及以上为最深色。
- 阅读天数、累计时长和阅读书籍数量。
- 按书籍汇总的累计阅读时长、批注原文、批注内容与书签。

报告是完全离线的单个 HTML 文件，可以直接归档或使用浏览器打开。

## 数据目录

摸读是便携软件，所有运行数据均保存在 `moread.exe` 同级的 `backend` 目录：

| 文件 | 内容 |
| --- | --- |
| `moread-settings.ini` | 阅读设置和窗口状态 |
| `reading-positions.json` | 每本书独立的稳定阅读位置；文件改名或移动后仍可按内容匹配 |
| `moread-library.json` | 批注与书签 |
| `moread-reading.json` | 每日、每本书和专注会话的阅读时长 |
| `*.json.bak` | JSON 数据自动备份 |
| `moread-reading-report.html` | 生成的阅读报告 |
| `layout-cache.json` | 按书籍和排版配置保存的后台预排版高度缓存 |
| `exports/` | 导出的 Markdown、HTML 和 JSON 批注 |

这些文件包含个人阅读数据，已通过 `.gitignore` 排除，不会随仓库提交。移动软件时，可以将整个 `release/lightweight` 文件夹一起复制。

## 直接使用

正式成品位于：

`release/lightweight/moread.exe`

双击即可运行，不需要安装，也不需要在目标电脑安装 Rust 或其他依赖。

推荐的便携目录结构：

```text
release/lightweight/
├─ moread.exe
└─ backend/
```

## 从源码构建

### 环境要求

- Windows 10 或 Windows 11（64 位）。
- Rust stable，目标工具链为 `x86_64-pc-windows-gnu`。
- GNU MinGW 工具链，并确保 `windres` 可以从命令行调用。

确认环境：

```powershell
rustc --version
cargo --version
rustup show
windres --version
```

安装并启用 Rust GNU 工具链：

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu
rustup default stable-x86_64-pc-windows-gnu
```

### 编译

仓库的 `.cargo/config.toml` 已指定 Windows GNU 目标，并配置 rsproxy 国内镜像。执行：

```powershell
cargo build --release
```

生成文件位于：

```text
target/x86_64-pc-windows-gnu/release/moread.exe
```

运行测试：

```powershell
cargo test --release
```

发布时，将生成的 `moread.exe` 复制到 `release/lightweight/` 即可。

## EPUB 与 DRM

摸读支持标准、未加密的 EPUB 文件。受 DRM 保护的电子书必须由内容提供方或阅读平台按照授权方式完成解密后才能读取；本项目不提供 DRM 绕过功能。

## 项目结构

```text
moread/
├─ .cargo/             # Cargo 目标平台与镜像配置
├─ assets/             # 图标、取色指针、清单和 Windows 资源
├─ release/lightweight # 便携正式版
├─ src/                # Rust 源码
├─ build.rs            # Windows 资源编译脚本
├─ Cargo.toml
└─ Cargo.lock
```

