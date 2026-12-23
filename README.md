# MemGo

![MemGo 图标](crates/mr-app/resources/app.png)

MemGo 是用 Rust 和 GPUI 编写的 Windows 内存监控与清理工具。主窗口展示物理内存、分页文件和系统工作集。拖动窗口边缘可以自由调整大小，宽窗口自动切换为三列。

支持按占用率或时间间隔自动清理，也可以手动选择清理区域。托盘图标显示实时内存占用率。按 F1 查看版本信息，使用指南和配置目录都在「帮助」菜单里。

## 下载与使用

从 [GitHub Releases](https://github.com/YanQuan-dozzy/MemGo/releases/latest) 下载 Windows x64 便携版，或[直接下载 v3.5.3](https://github.com/YanQuan-dozzy/MemGo/releases/download/v3.5.3/MemGo-3.5.3-Windows-x64-Portable.zip)。

1. 下载同一发布页的 `SHA256SUMS.txt`。在下载目录打开 PowerShell，运行 `Get-FileHash .\MemGo-3.5.3-Windows-x64-Portable.zip -Algorithm SHA256`，核对结果与文件中的校验值一致。v3.5.3 的主程序未签名。
2. 将压缩包完整解压到有写入权限的目录，保留 `portable.dat` 和 `vcruntime140.dll`，双击 `MemGo.exe`。
3. 查看内存占用无需管理员权限。需要清理时按提示授权。升级前可通过「文件 → 导出配置」备份设置。

## 查看内存变化

- **视图 → 内存趋势（F3）** 显示最近 60 次有效的物理内存占用率采样，每秒采样一次，最新值在右侧。纵轴随读数范围调整。下方列出系统提交量与上限、待机内存、已修改页面、进程数、线程数和句柄数。无法读取的指标显示为 `—`。
- **视图 → 清理记录（F4）** 列出本次运行最近 20 次清理的时间、触发原因、成功区域数和失败错误码，并统计全部区域成功的次数和平均占用变化。负值表示物理内存占用下降，正值表示上升。读数取自清理前后两次系统采样，也会受到其他进程活动的影响。
- **视图 → 进程排行（F5）** 按工作集大小显示当前权限可读取的前 10 个进程。仅在排行窗口可见时每 5 秒刷新，无法访问或已经退出的进程会跳过。工作集可能包含共享页面，各进程读数不能直接相加。
- **视图 → 桌面悬浮窗（F6）** 切换置顶小窗。拖动读数区域移动窗口，点击右侧 × 关闭。主窗口隐藏后，小窗仍会显示占用率和可用内存。重启后默认关闭。

按 Esc 或 Enter 关闭详情。趋势和记录只保存在内存中，退出或提权重启后重置。需要跨次运行保留清理结果时，可在「设置 → 高级」启用日志，日志文件为配置目录中的 `memgo.log`。

在清理记录里选择「按日汇总」可查看日志中最近 30 个有记录的日期。日报会跳过损坏的记录，打开期间有新记录写入时会自动刷新。两种视图都支持导出 CSV，明细和日报中的占用变化均以字节为单位。缺失的读数不会计入平均值。未开启日志的时段无法补录。

## 自动清理

以管理员身份运行后，按 F2 打开「内存清理」。以下两项均默认关闭，不影响手动清理。

- **持续达标才清理** 要求物理内存占用率持续达到所设阈值，默认 10 秒，可调为 1 至 300 秒。占用率下降、采样中断或阈值改变都会重新计时。定时清理独立生效。
- **全屏或演示时暂停自动清理** 根据 Windows 的全屏、演示状态和前台窗口边界判断，覆盖全屏游戏和视频。退出全屏后高占用重新计时，已到期的定时清理可在下一次采样时执行。原有 30 秒冷却仍然生效。

程序启动时会读取上次清理时间。如果该时间晚于当前系统时间，冷却和定时清理都从本次启动开始计时。运行期间调整系统时钟不会改变清理间隔。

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

通过「文件 → 导出配置」备份当前设置。导入支持不超过 1 MiB、含 `[memgo]` 或 `[memreduct]` 配置节和 `ReductMask2` 键的 INI 文件。导入会替换设置，缺省项恢复默认值。确认之前请核对清理范围和自动规则。启动项、计划任务和本机上次清理时间保持不变。配置导出不包含清理明细或进程列表。

## 许可与致谢

MemGo 采用 [GNU 通用公共许可证第 3 版](LICENSE)或任何后续版本（`GPL-3.0-or-later`），不提供任何担保。各发布版本对应的源代码可在 [Releases](https://github.com/YanQuan-dozzy/MemGo/releases) 的 **Source code** 中下载。

感谢 Henry++ 的 [Mem Reduct](https://github.com/henrypp/memreduct)。MemGo 沿用了其设计与部分配置格式，使用 Rust 和 GPUI 实现。第三方组件的来源及许可见[第三方声明](THIRD_PARTY_NOTICES.md)。
