# LinkEcho 单文件便携版

在 Windows x64 安装 Rust MSVC 工具链、Visual Studio 的 C++ 构建工具、Windows SDK 和 PowerShell 7。SDK 中的资源编译器用于嵌入图标、版本信息和权限清单。

在项目根目录运行以下命令。

```powershell
cargo test --locked
./packaging/single-file.ps1
```

脚本执行 `cargo build --locked --release`，读取 Cargo 报告的可执行文件，核对 x64 架构并将它原样复制到 `target/LinkEcho-Slint-x64.exe`。如果设置了 `CARGO_TARGET_DIR`，输出位置会随之改变。依赖已缓存时可传入 `-Offline`。

只需分发这个 EXE。Slint 界面在构建阶段编译，软件渲染器和程序资源一同链接进 EXE。应用文案只包含 `locales/app.yml` 中的 `zh` 和 `en`。字体、文件选择器和 Shell 集成使用 Windows 系统组件。启动时无需解压运行库。

在 Visual Studio 开发者 PowerShell 中可以检查生成物。

```powershell
dumpbin /dependents .\target\LinkEcho-Slint-x64.exe
Get-FileHash .\target\release\LinkEcho.exe, .\target\LinkEcho-Slint-x64.exe
```

正式版启动时会请求管理员权限。有关图标文件、还原记录、匹配偏好和快捷方式小箭头的说明，请参阅[中文 README](../README.md) 或 [English README](../README-en.md)。
