<h1 align="center">
  <img src="crates/mr-app/resources/app.png" width="88" height="88" alt=""><br>
  MemGo
</h1>

<p align="center">
  <strong>Windows 内存监控与清理工具</strong><br>
  追踪占用趋势，定位进程，按需清理。
</p>

<p align="center">
  <a href="https://github.com/YanQuan-dozzy/MemGo/releases/download/v3.5.3/MemGo-3.5.3-Windows-x64-Portable.zip"><img src="docs/images/download.svg" width="248" height="44" alt="下载 MemGo v3.5.3 Windows x64 便携版"></a>
</p>

<p align="center">
  <a href="https://github.com/YanQuan-dozzy/MemGo/releases/tag/v3.5.3">v3.5.3</a> ·
  <a href="#快速上手">快速上手</a> ·
  <a href="#常见问题">常见问题</a> ·
  <a href="#本地构建">本地构建</a>
</p>

<p align="center">
  <picture>
    <source media="(max-width: 600px)" srcset="docs/images/overview-mobile.png">
    <img src="docs/images/overview.png" width="100%" alt="MemGo 主窗口，分别显示物理内存、分页文件和系统工作集的占用率、已用量与可用量">
  </picture>
</p>

## 快速上手

1. 下载 [Windows x64 便携版](https://github.com/YanQuan-dozzy/MemGo/releases/download/v3.5.3/MemGo-3.5.3-Windows-x64-Portable.zip)（v3.5.3，约 6.3 MiB），或到 [Releases](https://github.com/YanQuan-dozzy/MemGo/releases/latest) 查看最新版本。v3.5.3 的主程序未签名，建议先按下方说明校验压缩包。
2. 完整解压到可写目录，保留 `portable.dat` 和 `vcruntime140.dll`。双击 **`MemGo.exe`** 即可查看内存，无需管理员权限。
3. 点击「清理内存」或在主界面按 <kbd>Enter</kbd>，按提示授权。只想清理一个区域时，点按钮右侧的下拉箭头。按 <kbd>F4</kbd> 查看结果。

<details>
<summary>如何校验下载的压缩包？</summary>

在下载目录打开 PowerShell，运行以下命令，将结果与同一发布页的 [SHA256SUMS.txt](https://github.com/YanQuan-dozzy/MemGo/releases/download/v3.5.3/SHA256SUMS.txt) 对照。若不一致，请勿运行，重新下载后再校验。

```powershell
Get-FileHash .\MemGo-3.5.3-Windows-x64-Portable.zip -Algorithm SHA256
```

</details>

## 查看内存变化

拉宽主窗口可以并排查看物理内存、分页文件和系统工作集。发现占用率突然升高时，先看「内存趋势」中的高峰持续了多久，再打开「进程排行」查看哪些进程占用较多。

<p align="center">
  <a href="docs/images/trend.png"><img src="docs/images/trend.png" width="32%" alt="内存趋势，显示物理内存占用曲线和系统指标"></a>
  <a href="docs/images/history.png"><img src="docs/images/history.png" width="32%" alt="清理记录，显示触发方式、成功区域数和占用变化"></a>
  <a href="docs/images/processes.png"><img src="docs/images/processes.png" width="32%" alt="进程排行，按工作集大小列出进程名与 PID"></a>
  <br>
  <sub>内存趋势 · 清理记录 · 进程排行（示例数据）</sub>
</p>

可以从「视图」菜单打开面板，也可以使用以下快捷键。按 <kbd>Esc</kbd> 或 <kbd>Enter</kbd> 关闭详情。

- <kbd>F3</kbd> **内存趋势**每秒采样一次，显示最近 60 次有效读数。最新值在右侧，纵轴随读数范围调整。
- <kbd>F4</kbd> **清理记录**列出本次运行最近 20 次清理的时间、触发原因、成功区域数和失败错误码。
- <kbd>F5</kbd> **进程排行**按工作集大小列出可读取的前 10 个进程，仅在面板可见时每 5 秒刷新。
- <kbd>F6</kbd> **桌面悬浮窗**置顶显示占用率和可用内存。拖动读数区域可移动它，隐藏主窗口后仍可查看。点击右侧 × 关闭，重启后默认关闭。

![桌面悬浮窗显示物理内存占用率与可用内存](docs/images/widget.png)

<details>
<summary>如何读懂趋势、进程排行和清理结果？</summary>

- **趋势**下方还显示系统提交量与上限、待机内存、已修改页面、进程数、线程数和句柄数。无法读取的指标显示为 `—`。
- **进程排行**会跳过已退出或当前权限无法访问的进程。多个进程可能共享同一页内存，直接相加会重复计算。
- **清理记录**顶部汇总了全部区域都成功的次数和平均占用变化。占用变化等于清理后的物理内存已用量减去清理前的已用量。负值表示下降，正值表示上升。两次采样之间，其他进程也可能在申请或释放内存，判断清理是否成功请看区域数和错误码。

</details>

<details>
<summary>怎样保留历史记录、按日汇总并导出 CSV？</summary>

趋势和最近的清理记录保存在内存中，退出或提权重启后会重置。需要跨次运行查看结果时，按 <kbd>F2</kbd>，在「高级」中勾选「把清理结果写入日志」。此后每次清理都会追加到配置目录下的 `memgo.log`，此前的记录无法补录。

按 <kbd>F4</kbd> 选择「按日汇总」，或打开「文件 → 清理日志按日汇总」，查看最近 30 个有记录的日期。日报跳过损坏的记录，有新日志写入时自动刷新。明细和日报都支持「导出 CSV」，占用变化以字节为单位，缺失读数不计入平均值。

</details>

## 自动清理

**自动清理默认关闭。** 按 <kbd>F2</kbd> 打开设置，选择「内存清理」。如果窗口右上角显示「标准权限」，按页面提示以管理员身份重启。在「清理区域」中勾选要处理的项目，再设置触发条件。

要跳过短暂的占用高峰，可勾选「物理内存占用达到」并设为 **90%**，再勾选「持续达标才清理」并设为 **10 秒**，保持定时清理关闭。如果第 8 秒占用率回落到 90% 以下，这次就不会触发。

<table>
  <thead>
    <tr><th width="80">规则</th><th>触发条件</th></tr>
  </thead>
  <tbody>
    <tr>
      <td>占用阈值</td>
      <td>物理内存占用达到设定比例时触发。开启「持续达标才清理」后，需连续达标 1 至 300 秒，默认 10 秒。</td>
    </tr>
    <tr>
      <td>定时清理</td>
      <td>勾选「每隔」，设置 1 至 1440 分钟的间隔，默认 30 分钟。定时清理独立于占用率条件。</td>
    </tr>
    <tr>
      <td>全屏暂停</td>
      <td>全屏或演示期间暂停两种自动规则。恢复后重新计算持续时间，已到期的定时清理可在下一次采样时执行。</td>
    </tr>
  </tbody>
</table>

每次清理后，自动清理有 **30 秒冷却时间**。持续时间和全屏暂停规则不影响手动清理。清理「待机列表」或「已修改页面列表」可能导致短暂卡顿，默认不纳入自动清理。

<details>
<summary>查看设置示例与计时规则</summary>

<img src="docs/images/smart.png" width="360" alt="示例设置，物理内存占用达到 90% 并持续 10 秒才清理，全屏时暂停">

占用率低于阈值、采样中断或阈值改变都会让持续时间重新计算。启动时 MemGo 会读取上次清理时间。如果该时间晚于当前系统时间，冷却和定时清理都从本次启动开始计时。运行期间调整系统时钟不会改变清理间隔。

</details>

## 常见问题

<details>
<summary>关闭窗口后怎样彻底退出？</summary>

托盘可用时，点击主窗口的 × 会将窗口隐藏，托盘数字继续显示实时物理内存占用率。默认单击托盘图标可以显示或隐藏主窗口，右键可打开菜单。要结束进程，选择「文件 → 退出」或托盘菜单中的「退出」。

</details>

<details>
<summary>升级后为什么仍看到旧图标或旧界面？</summary>

MemGo 同时只运行一个实例。旧版仍在托盘中时，双击另一个版本会唤起旧窗口。升级前先通过「文件 → 导出配置」备份设置，再选择「文件 → 退出」，然后启动新目录中的 `MemGo.exe`。如果更换了程序目录，也请检查快捷方式和开机启动项的路径。

按 <kbd>F1</kbd> 查看版本信息，使用说明在「帮助 → 使用指南」中。v3.5.3 便携版发布时仍使用旧图标。本页顶部的青绿色内存条图标已用于 `main` 分支，可通过[本地构建](#本地构建)查看。

</details>

<details>
<summary>配置和日志保存在哪里？</summary>

在「帮助 → 打开配置目录」中查看当前目录。日志启用后，`memgo.log` 与 `memgo.ini` 位于同一目录。

| 运行方式 | 配置位置 |
| --- | --- |
| 便携版 | `MemGo.exe` 同目录的 `memgo.ini` |
| 普通模式 | `%APPDATA%\MemGo\memgo.ini` |

启动时传入 `-portable`，或程序目录内存在 `portable.dat`、`memgo.ini`、旧版 `memreduct.ini` 中的任一文件，即启用便携模式。

找不到新配置时，便携模式会尝试读取同目录的 `memreduct.ini`，普通模式会尝试读取 `%APPDATA%\MemReduct-Rust\memreduct.ini`。保存时只写新文件，旧版开机启动项和计划任务不会自动改名。

</details>

<details>
<summary>如何在两台电脑之间迁移配置？</summary>

在原电脑选择「文件 → 导出配置」，再在目标电脑选择「文件 → 导入配置」。导入前请核对清理范围和自动规则。确认后会替换当前设置，文件中缺少的选项恢复默认值。

导入文件须为不超过 1 MiB 的 `.ini` 文件，含 `[memgo]` 或 `[memreduct]` 配置节及 `ReductMask2` 键。导入保留本机的启动项、计划任务和上次清理时间。导出的配置不包含清理明细或进程列表。

</details>

## 本地构建

MemGo 使用 Rust 和 GPUI 开发。请在 Windows 上安装 Rust MSVC 工具链、Visual Studio C++ 生成工具和 Windows SDK。如果正在运行 `target\release\MemGo.exe`，请先从托盘退出，以免 Windows 阻止替换。

在仓库根目录打开 PowerShell，执行以下命令。

```powershell
cargo build --release --locked -p mr-app
cargo test --locked --workspace
```

构建产物为 `target\release\MemGo.exe`。运行 `.\tools\shot.ps1` 可在 `target\shots` 生成离屏截图，详见[截图和图标工具](tools/README.md)。

| 模块 | 职责 |
| --- | --- |
| [mr-app](crates/mr-app) | GPUI 界面、自动清理规则、趋势与报表 |
| [mr-core](crates/mr-core) | 内存采样、进程统计、清理操作与配置读写 |
| [mr-platform](crates/mr-platform) | Windows 托盘、全局热键、窗口与开机启动 |

## 许可与致谢

MemGo 采用 [GNU 通用公共许可证第 3 版](LICENSE)或任何后续版本（`GPL-3.0-or-later`），不提供任何担保。可在 [Releases](https://github.com/YanQuan-dozzy/MemGo/releases) 的 **Source code** 中下载各版本源码。

感谢 Henry++ 的 [Mem Reduct](https://github.com/henrypp/memreduct)。MemGo 沿用了其设计与部分配置格式。第三方组件的来源及许可见[第三方声明](THIRD_PARTY_NOTICES.md)。
