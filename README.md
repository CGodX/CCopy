<div align="center">
  <img src="docs/assets/logo.svg" width="80" height="80" alt="" />
  <h1>CCopy</h1>
  <p>Windows 和 macOS 剪贴板历史工具，用 Rust 和 Slint 构建。</p>
  <p>按 <kbd>Alt</kbd> + <kbd>V</kbd> 找回复制过的文字、截图和文件，按 <kbd>Enter</kbd> 恢复到剪贴板。</p>
  <p>
    <a href="https://github.com/CGodX/CCopy/releases/latest"><img alt="最新版本" src="https://img.shields.io/github/v/release/CGodX/CCopy?style=for-the-badge&amp;logo=github&amp;labelColor=252B38&amp;color=1565CF" /></a>
    <a href="https://github.com/CGodX/CCopy/releases"><img alt="GitHub 累计下载量" src="https://img.shields.io/github/downloads/CGodX/CCopy/total?style=for-the-badge&amp;labelColor=252B38&amp;color=blue" /></a>
    <a href="https://github.com/CGodX/CCopy/stargazers"><img alt="GitHub Stars" src="https://img.shields.io/github/stars/CGodX/CCopy?style=for-the-badge&amp;labelColor=252B38&amp;color=986204" /></a>
    <a href="https://github.com/CGodX/CCopy/forks"><img alt="GitHub Forks" src="https://img.shields.io/github/forks/CGodX/CCopy?style=for-the-badge&amp;labelColor=252B38&amp;color=087864" /></a>
  </p>
  <p>
    <a href="https://cgodx.github.io/CCopy/">官网</a> ·
    <a href="https://cgodx.github.io/CCopy/#playground">在线体验</a> ·
    <a href="https://github.com/CGodX/CCopy/releases/latest">下载最新版</a> ·
    <a href="https://gitee.com/ccgod/CCopy/releases">Gitee 镜像</a> ·
    <a href="https://github.com/CGodX/CCopy/issues">问题反馈</a>
  </p>
</div>

<p align="center">
  <b>简体中文</b> |
  <a href="./README.en.md">English</a> |
  <a href="./docs/i18n/README.zh-TW.md">繁體中文</a> |
  <a href="./docs/i18n/README.ja.md">日本語</a> |
  <a href="./docs/i18n/README.ko.md">한국어</a> |
  <a href="./docs/i18n/README.es.md">Español</a> |
  <a href="./docs/i18n/README.fr.md">Français</a> |
  <a href="./docs/i18n/README.de.md">Deutsch</a> |
  <a href="./docs/i18n/README.ru.md">Русский</a>
</p>

## 下载与安装

从 [GitHub Releases](https://github.com/CGodX/CCopy/releases/latest) 或 [Gitee 发行版](https://gitee.com/ccgod/CCopy/releases) 选择对应的安装包。上方下载量统计 GitHub 所有发行版的附件下载次数，不含 Gitee 镜像。

| 系统 | 安装包 | 安装后 |
| --- | --- | --- |
| Windows 10 / 11（x64） | 运行 `*-setup.exe` | 从系统托盘打开设置 |
| macOS（Apple 芯片） | 打开 `*.dmg`，将 CCopy 拖到「应用程序」 | 从菜单栏打开设置，Dock 中不显示图标 |

> macOS 版使用临时签名（Ad-hoc），未经 Apple 公证，首次打开时系统可能会拦截。

## 功能特性

| 场景 | 操作 |
| --- | --- |
| 找回刚复制的内容 | 按文本、图片或文件筛选，输入关键词搜索。截图和图片文件可直接预览。 |
| 保存常用片段 | 按 `F2` 添加备注。搜索优先显示备注匹配的记录，自动清理会跳过带备注的内容。 |
| 连续粘贴多条记录 | 点击标题栏的图钉固定面板。Windows 下，面板可在光标附近弹出。 |
| 管理本地历史 | 记录保存在本机 SQLite 数据库中。可在设置里查看分类统计、调整清理规则和全局快捷键。 |
| 跨设备使用 | 可选配 WebDAV，同步全部记录或只同步带备注的内容，图片可单独控制。 |
| 多语言界面 | 内置 9 种常用语言，默认跟随系统语言，支持在设置页「通用 → 界面语言」中即时热切换。 |

## 截图展示

截图中的剪贴板记录和统计数字均为演示数据。

<img src="assets/main.png" alt="CCopy 主界面，展示文本备注、图片预览和文件记录" width="500" />

<img src="assets/settings.png" alt="CCopy 通用设置和历史记录统计" width="575" />

## 快捷键

| 快捷键 | 操作 |
|---|---|
| `Alt + V` | 唤起面板（macOS 为 `Option + V`，可在设置中修改） |
| `↑` / `↓` | 在列表中上下切换选中项 |
| `Alt + ←` / `Alt + →` | 切换分类筛选 |
| `Enter` | 恢复选中项。Windows 自动粘贴到原窗口，macOS 请在目标窗口按 `⌘ + V` |
| `F2` | 编辑当前记录的备注 |
| `Esc` | 关闭面板 |

## 更新记录

### v0.5.1

- 修复 Windows 下设置页语言下拉箭头与选中勾选符号因字体缺字显示为方块的问题，替换为 SVG 图标。
- 优化设置页「通用」Tab 布局：移除多余外层滚动条，将「更新」区调整为单行紧凑布局并补充视觉分隔。

### v0.5.0

- 新增完整国际化（i18n）能力：内置 9 种高频语言（简体中文、English、繁體中文、日本語、한국어、Español、Français、Deutsch、Русский），应用默认跟随系统语言，未命中时回退 English。
- 支持运行时即时热切换：在设置页「通用 → 界面语言」切换后，主面板、设置窗口、分类栏、列表标签与系统托盘菜单立即生效，无需重启。
- 官网（GitHub Pages）同步支持 9 语言自动检测与顶栏切换器，新增 `README.en.md` 及 `docs/i18n/` 多语言文档（根目录 `README.md` 保持默认简体中文）。
- 同步更新应用与托盘图标资源。

### v0.4.11

- 更新应用图标。macOS Finder 和菜单栏共用弧形 C 字标，菜单栏图标随系统切换明暗。
- macOS 隐藏 Dock 图标，可从菜单栏打开设置。应用和 DMG 使用临时签名（Ad-hoc），打包后会挂载 DMG 校验应用签名。
- macOS 版本未经 Apple 公证，首次打开时系统可能会拦截。

### v0.4.10

- 主面板视觉重构与紧凑卡片布局：按内容行数自适应卡片高度（单行紧凑、多行最多 3 行自动省略并加设内层裁切防异体字溢出），图片/图片文件采用 `560px` 高清全宽缩略图与左上角悬浮信息胶囊，悬停操作胶囊浮动不挤压文字。
- 支持图片文件缩略图预览：复制 `.png`/`.jpg`/`.webp`/`.bmp`/`.gif` 等图片文件时自动生成并缓存缩略图，源文件清理后仍可回显缓存预览。
- 长列表滚动稳定性升级：Slint 实时回传卡片真实排版高度消除长列表累积 `Y` 坐标漂移，配合可视区优先插队队列与双阈值迟滞释放，彻底消除列表靠后位置图片消失或闪烁的问题。
- 剪贴板乱码实时拦截与库表自愈：识别并逆向还原外部软件将 UTF-8 `CF_HTML`/`RTF` 误写入 UTF-16LE 产生的双字节错位乱码（如 `敖獲潩...〰〰〰`），自动提取正文或清理空包装垃圾记录，启动时自动修复历史库。

### v0.4.9

- 修复循环复制：新增系统剪贴板序号 + 像素抽样指纹 + 写入窗口多层防回环守卫，先探测格式避免触发延迟渲染死循环，原格式写回 HTML/RTF，并过滤自身/托盘窗口与残留修饰键。
- 修复连续截图丢失：剪贴板监听拆分为毫秒级内存抓取与后台编码落盘双阶段，增加 `OpenClipboard` 争抢退避重试，位图优先于临时路径，修复空文件列表早退与文本缩进裁剪。
- 修复长列表滚动缩略图异常与缺失：恢复 `ScrollView` 精确坐标布局并保留可视区 ±1 屏动态纹理释放，采用原子临时文件写入消除抢读竞态并支持缺图自愈。
- 修复启动去重误删带备注记录、搜索反斜杠未转义、WebDAV 同步 `ETag` 增量缓存、后台下载同步图片、清空备注多端同步及搜索框 `Del` 误删问题。
- 新增 GitHub Pages 官网（含更新记录与双源下载）并在设置页「关于」中新增官网与 GitHub 入口。

### v0.4.8

- 降低图片历史浏览的内存开销：列表虚拟化，仅保留可视区域附近的缩略图，隐藏面板后释放模型中的图片引用。
- 已有合格缩略图时直接读取 PNG 尺寸信息，避免重复解码完整原图。
- 缩略图后台任务使用单工作线程，搜索和分类重载时淘汰旧任务，翻页时保留前页任务。

## 同步功能

通过 WebDAV 在多设备间同步剪贴板历史，设置页配置 WebDAV 地址、账号密码后即可使用。

### 同步规则

同步受两个开关控制，组合决定哪些内容会被同步：

| 开关 | 作用 |
|---|---|
| **仅同步标记内容** | 开启后，所有类型（文本/图片/文件）都需有备注才会同步 |
| **同步图片** | 图片是否参与同步的总开关（关闭则图片永不同步） |

各类型内容在不同开关组合下的同步行为：

| 内容类型 | 仅同步标记=开 + 同步图片=开 | 仅同步标记=开 + 同步图片=关 | 仅同步标记=关 + 同步图片=开 | 仅同步标记=关 + 同步图片=关 |
|---|---|---|---|---|
| 文本/文件 | 需有备注 | 需有备注 | 全部同步 | 全部同步 |
| 图片 | 需有备注 | 不同步 | 全部同步 | 不同步 |

> 简单理解：「仅同步标记内容」对所有类型生效；「同步图片」是图片的额外总开关。

### 删除同步

- 本地删除记录会推送删除标记到远端，其他设备同步后也会删除
- 若本地误删，只要远端尚未收到删除标记，重新同步可从远端恢复

### 防回环与冲突

- 采用 LWW（Last Write Wins）策略：按 `updated_at` 时间戳判断，本地较新则跳过远端覆盖
- 同一内容（相同 hash）只保留最新版本，避免循环同步

## 仓库镜像

本仓库同步维护于 GitHub 与 Gitee：

- GitHub：https://github.com/CGodX/CCopy
- Gitee：https://gitee.com/ccgod/CCopy

代码 push 后自动镜像到 Gitee；Release 制品构建完成后自动同步上传到 Gitee Release。应用内更新检查优先走 Gitee，失败降级 GitHub。

## 依赖

- Rust 1.88+
- Slint 1.16.1

## 编译

```bash
cargo build --release
```

## 打包

使用 cargo-packager 生成安装包：

```bash
# Windows NSIS 安装包
cargo packager --release --formats nsis

# macOS DMG
bash packager/macos.sh
```

## 开发

调试模式自动启用 Slint 热重载，修改 `src/ui/main.slint` 后保存即可看到变化：

```bash
cargo run
```

## 项目结构

```
CCopy/
├── locales/                  # 9 语言国际化词典 JSON
├── src/
│   ├── ui/
│   │   ├── main.slint        # 主界面 UI 定义
│   │   ├── settings.slint    # 设置页 UI 定义
│   │   ├── i18n.slint        # 国际化全局属性定义
│   │   └── mod.rs            # UI 模块声明
│   ├── main.rs               # 主入口
│   ├── i18n.rs               # 国际化与系统语言检测
│   ├── clipboard_history.rs  # 剪贴板监听
│   ├── clipboard_item.rs     # 数据结构
│   ├── storage.rs            # SQLite 存储
│   ├── categories.rs         # 分类逻辑
│   ├── filter.rs             # 搜索过滤
│   ├── platform.rs           # 平台相关（窗口定位、粘贴）
│   ├── hotkey.rs             # 全局热键
│   ├── autostart.rs          # 开机自启
│   ├── settings.rs           # 设置管理
│   ├── sync/                # WebDAV 同步
│   ├── updater.rs            # 更新检查
│   ├── tray.rs               # 系统托盘
│   ├── drag.rs               # 窗口拖动
│   └── common.rs             # 公共工具
├── docs/                    # GitHub Pages 官网
├── build.rs                  # Slint UI 编译脚本
├── packager/                 # 打包资源（图标、NSI 脚本）
└── Cargo.toml
```
