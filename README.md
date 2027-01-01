# Pomo Timer（Windows 原生 Rust 番茄钟）

使用 **Rust + egui/eframe + tiny-skia + fontdue + 纯 Win32 原生 API** 打造的轻量级 Windows 桌面番茄钟，采用纯净现代扁平设计语言（Modern Flat Design）、横向桌面时计布局、无背景扁平番茄图标、桌面悬浮条与全天候原生系统托盘常驻能力。

## ✨ 核心特性

### 1. 现代扁平视觉体系与克制配色
- **横向桌面时计布局 (`664 × 484`)**：顶部统一分段主导航（专注 / 日倒 / 统计 / 设置）与右上角窗口置顶/收起到托盘控制，纯净无阴影平面卡片搭配 `1px` 清晰轮廓线。
- **极简扁平计时圆环**：纯平实色环形轨道 + 12 点精密微刻度 + 纯平圆角进度弧，信息聚焦零干扰。
- **多字重原生 Windows 11 排版**：自动加载 `Segoe UI Semilight / Regular / Semibold` 与微软雅黑多字重字体，并全线采用定制扁平下拉菜单、分段控制器与步进器。
- **固定克制配色（拒绝花哨）**：
  - **专注强调色**：固定为温润醒目的 **朱砂番茄红 (`#D64D4A`)**。
  - **休息强调色与图标**：固定为低饱和舒缓护眼的 **番茄蒂叶绿 (`#4C8253`)** 与扁平 **极简圆润双芽** 图标。
  - **日倒计时强调色**：固定为默认 **暖阳琥珀 (`#D68A3D`)**。
- **浅色 / 深色 / 跟随系统**三模式无缝切换，内置纯透明无背景扁平番茄图标（`.ico` 多分辨率内嵌）。

### 2. 纯 Win32 系统托盘 + 桌面悬浮条
- **全天候原生系统托盘 (`Shell_NotifyIconW`)**：独立后台线程 24/7 驱动计时、托盘图标与悬浮条，即使主窗口隐藏至托盘也永不卡顿；左键开关主面板，右键呼出快捷操作菜单（开始/暂停、`+5 分钟`、跳过、重置、重置长休息周期、切换预设、显隐悬浮条、退出）。
- **桌面悬浮条 (`UpdateLayeredWindow` 逐像素透明)**：左侧展示今日工作倒计时，右侧实时呈现番茄进度与剩余时间；支持拖动至屏幕任意位置并自动记忆坐标，左键开合面板，右键快捷菜单。

### 3. 完整番茄工作流、日倒计时与数据统计
- **防漂移计时引擎**：基于系统墙上时钟计算剩余时间，休眠/唤醒后自动精准同步。
- **快捷节奏与灵活控制**：内置 `15 / 5`、`25 / 5`、`50 / 10` 及自定义预设保存；随时 `+5 分钟`，专注自动切入休息后 60 秒内支持无缝回滚续时。
- **工作倒计时（「日倒」页）**：设定每日上下班时段与快捷班次，实时呈现剩余百分比、精确到秒的倒计时与扁平进度条。
- **专注统计与 CSV 导出**：4 项关键指标卡（完成番茄、专注时长、完成率、连续打卡）、周/月/年交互式柱状图、自定义跨天时间（默认凌晨 04:00），支持一键导出带 UTF-8 BOM 的中文无乱码 CSV。
- **内置合成提示音 & 系统集成**：纯内存合成 5 款悦耳提示音（`Glass`、`Hero`、`Ping`、`Purr`、`Pop`）与静音模式，支持 Windows Toast 通知与免管理员权限开机自启。

## 📦 下载与便携绿色版（Portable）

前往 [Releases](https://github.com/Blinnnnnk/Pomo-Timer/releases) 下载 `PomoTimer-v0.1.0-windows-x64-portable.zip`，解压后直接双击 `PomoTimer.exe` 即可运行，无需安装任何运行库或写入系统安装目录。

- **便携数据存储**：当 `PomoTimer.exe` 同级目录存在 `data\` 文件夹（便携包默认自带）或 `portable.txt` 文件时，配置（`settings.json`）与历史记录（`history.json`）均保存在同级 `data\` 目录内，可随文件夹或 U 盘自由迁移。
- **常规数据存储**：若单独移动 `PomoTimer.exe` 且同级无 `data\` 目录，数据将自动保存在 `%APPDATA%\PomoTimerClone\data\`。

## 🛠 从源码编译

环境要求：Windows 10 / 11 (x64) + Rust 工具链（`stable-x86_64-pc-windows-msvc`）。

```powershell
# 运行单元测试
cargo test

# 编译 Release 可执行文件（输出至 target\release\PomoTimer.exe）
cargo build --release
```

## 📁 源码结构

```text
.
├── Cargo.toml               # 依赖与 Release 优化配置
├── Cargo.lock               # 锁定依赖版本，保证可复现构建
├── build.rs                 # 内嵌透明多分辨率 app_icon.ico 与版本信息
├── LICENSE                  # MIT 开源协议
├── assets/
│   ├── AppIcon_Fluent.png   # 512px 无背景透明扁平番茄矢量渲染图
│   └── app_icon.ico         # 多分辨率透明 Windows 图标 (16–256px)
├── src/
│   ├── main.rs              # 无控制台 Windows 入口与窗口图标加载
│   ├── app.rs               # 664×484 顶部 Fluent 导航框架与 24/7 后台协调线程
│   ├── models.rs            # 数据模型、固定强调色、日倒计时与跨天日历
│   ├── storage.rs           # 便携/AppData 双模式 JSON 原子存储与 UTF-8 BOM CSV 导出
│   ├── sound.rs             # 内存 WAV 提示音合成与 Windows 通知
│   ├── platform.rs          # 深浅色检测、开机自启注册表、Win32 透明悬浮条
│   ├── timer_engine.rs      # 防漂移计时引擎、预设、+5m 与 60s 回滚合并逻辑
│   ├── artwork.rs           # tiny-skia 扁平表盘/番茄/双叶嫩芽/悬浮条渲染引擎
│   ├── tray.rs              # 纯 Win32 Shell_NotifyIconW 系统托盘与右键菜单线程
│   ├── ui_theme.rs          # 多字重 Windows 11 字体、扁平卡片与定制控件库
│   ├── ui_timer_tab.rs      # 「专注」扁平表盘、控制坞与今日番茄收获页
│   ├── ui_day_tab.rs        # 「日倒」工作时段倒计时与悬浮条配置页
│   ├── ui_history_tab.rs    # 「统计」指标卡、交互柱状图与近期记录页
│   └── ui_settings_tab.rs   # 「设置」Windows 11 双栏设置中心
└── README.md
```

## 📄 开源协议

本项目基于 [MIT License](LICENSE) 开源。
