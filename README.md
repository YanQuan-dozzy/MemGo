# MemGo

![MemGo 图标](crates/mr-app/resources/app.png)

MemGo 是用 Rust 和 GPUI 编写的 Windows 内存监控与清理工具。主窗口展示物理内存、分页文件和系统工作集。拖动窗口边缘可以自由调整大小，宽窗口自动切换为三列。

支持按占用率或时间间隔自动清理，也可以手动选择清理区域。托盘图标显示实时内存占用率。按 F1 查看版本信息，使用指南和配置目录都在「帮助」菜单里。

## 构建与测试

在安装了 Rust MSVC 工具链、Visual Studio C++ 生成工具和 Windows SDK 的 Windows 环境中运行以下命令。

```powershell
cargo build --release --locked -p mr-app
cargo test --locked --workspace
.\tools\shot.ps1
```

发布版位于 `target/release/MemGo.exe`。离屏截图保存在 `target/shots`，详见[截图和图标工具](tools/README.md)。

## 配置

默认配置为 `%APPDATA%\MemGo\memgo.ini`。如果该文件不存在，程序会尝试读取 `%APPDATA%\MemReduct-Rust\memreduct.ini`。保存设置时只写入新文件。

使用 `-portable` 参数，或在程序旁放置 `portable.dat`、`memgo.ini` 或旧版 `memreduct.ini`，即可使用便携模式。此时配置保存在程序目录。旧版开机启动项和计划任务不会自动改名。

## 许可

项目沿用 Henry++ 的 Mem Reduct 设计与部分配置格式，使用 GPL-3.0-or-later 许可。
