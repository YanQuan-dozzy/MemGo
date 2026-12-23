# 界面验收

在 Windows 上从项目根目录运行以下命令。

```powershell
.\tools\shot.ps1
```

脚本启用 Cargo 的 `screenshots` 功能，在隐藏的 GPUI 窗口中绘制 31 个场景，直接将渲染结果保存到 `target/shots`。可用 `-OutDir` 指定目录，相对路径以项目根目录为准。同名 PNG 会被覆盖。

验收覆盖默认窗口、最小窗口、宽窗口、中英文、明暗主题、菜单、设置、对话框和独立悬浮窗。常规页面使用实时内存读数，趋势曲线、进程排行、清理记录、按日汇总、导入预览和管理员设置使用模拟数据。截图不包含系统标题栏。脚本会校验尺寸和空白画面，不会截取桌面、向其他应用发送输入、创建托盘图标或执行内存清理。

## 图标资源

`crates/mr-app/resources/app-master.png` 是由内置 imagegen 生成的透明原图，生成提示词保存在 [icon-prompt.txt](icon-prompt.txt)。替换原图后运行以下命令重新打包 Windows 多尺寸图标 `app.ico` 和关于页图标 `app.png`，并导出各尺寸预览。

```powershell
.\tools\make-icon.ps1 -PreviewDir target/shots
```
