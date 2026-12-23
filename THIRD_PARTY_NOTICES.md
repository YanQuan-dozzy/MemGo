# MemGo 第三方声明

MemGo 的项目许可为 [GPL-3.0-or-later](LICENSE)。下列组件保留各自的版权与许可。本文对应 [v3.5.3 的 Windows x64 便携版](https://github.com/YanQuan-dozzy/MemGo/releases/tag/v3.5.3)。

## 原作与实现

[Mem Reduct](https://github.com/henrypp/memreduct) © 2011–2026 Henry++。MemGo 沿用了原作的内存清理设计与部分 INI 配置格式，使用 Rust 和 GPUI 实现，并增加了内存趋势、清理日报和桌面悬浮窗等功能。

应用图标的来源和生成过程见[图标资源说明](tools/README.md#图标资源)。

## Rust 依赖

下表列出工作区直接使用的第三方库。版本取自 [Cargo.lock](Cargo.lock)，许可表达式取自相应版本的 Cargo 清单。

| 组件 | 用途 | 许可 |
| --- | --- | --- |
| [gpui](https://crates.io/crates/gpui/0.3.0)、[gpui_platform](https://crates.io/crates/gpui_platform/0.3.0) | 界面与窗口 | Apache-2.0 |
| [windows](https://crates.io/crates/windows/0.62.2)、[windows-registry](https://crates.io/crates/windows-registry/0.6.1) | Windows API 与注册表 | MIT OR Apache-2.0 |
| [raw-window-handle](https://crates.io/crates/raw-window-handle/0.6.2) | 原生窗口句柄 | MIT OR Apache-2.0 OR Zlib |
| [async-channel](https://crates.io/crates/async-channel/2.5.0) | 异步消息 | Apache-2.0 OR MIT |
| [tempfile](https://crates.io/crates/tempfile/3.27.0) | 临时文件 | MIT OR Apache-2.0 |
| [uuid](https://crates.io/crates/uuid/1.29.3) | 托盘标识 | Apache-2.0 OR MIT |
| [anyhow](https://crates.io/crates/anyhow/1.0.105) | 截图工具的错误处理 | MIT OR Apache-2.0 |
| [embed-resource](https://crates.io/crates/embed-resource/3.0.12) | 构建时嵌入 Windows 资源 | MIT |

[下载 v3.5.3 许可文件包](https://github.com/YanQuan-dozzy/MemGo/releases/download/v3.5.3/MemGo-3.5.3-Licenses.zip)。其中 `THIRD-PARTY-LICENSES.txt` 按包名和版本索引 Windows x64 默认构建的直接及传递依赖，`rust/COPYRIGHT-library.html` 收录 Rust 标准库的版权和许可声明。依赖清单的范围可用以下命令复核。

```powershell
cargo tree --locked -p mr-app --target x86_64-pc-windows-msvc --edges normal --prefix none --no-dedupe --format "{p} {l}" | Sort-Object -Unique
```

## 便携版随附文件

- `COPYING.txt` 为 GNU GPL 第 3 版全文。[对应版本的源代码和构建说明](https://github.com/YanQuan-dozzy/MemGo/tree/v3.5.3)可单独下载。
- `GPUI-LICENSE.txt` 来自 [GPUI](https://github.com/zed-industries/gpui)，© 2022–2025 Zed Industries, Inc.，采用 Apache-2.0 许可。
- `vcruntime140.dll` 为 Microsoft Visual C++ x64 运行库，© Microsoft Corporation，适用微软软件许可条款。参见[微软关于分发 Visual C++ 文件的说明](https://learn.microsoft.com/zh-cn/cpp/windows/redistributing-visual-cpp-files)。
