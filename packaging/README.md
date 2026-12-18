# LinkEcho 单文件打包

在 Windows x64 上使用 PowerShell 7、Windows SDK 中的 MakePri 和 mt，以及 .NET Framework 4.x 的 csc。启动器使用 .NET Framework 4.5 及以上的压缩 API。主程序仍使用 Rust 和 WinUI。

从项目根目录运行。先准备版本一致的 WinUI 自包含运行库、对应的运行时清单及 Release 主程序。运行时清单需要包含 WinUI 激活信息，由项目的 build.rs 合入管理员权限声明。

```powershell
$env:LINKECHO_RUNTIME_MANIFEST = (Resolve-Path 'target/inspect/portable/app.manifest').Path
cargo build --locked --release
if ($LASTEXITCODE -eq 0) {
    ./packaging/single-file.ps1 -RuntimeDir ./target/portable -App ./target/release/LinkEcho.exe
}
```

若已有完整的目录版，也可直接打包。

```powershell
$bundle = './target/LinkEcho-2.0-Miuix-x64'
./packaging/single-file.ps1 -RuntimeDir $bundle -App "$bundle/LinkEcho.exe"
```

输出为 `target/LinkEcho-2.0-Miuix-x64.exe`，可用 `-OutputFile` 指定其他路径。只分发这一个文件。脚本保留 zh-CN 和 en-US 的 MUI 文件，并重建 4 个 PRI 索引。构建过程中会检查语言、资源数量、首次解压、并发启动、缓存复用和损坏修复。测试使用独立目录，不启动管理员程序。

启动器按清单摘要将运行文件缓存在 `%ProgramData%\LinkEcho.Runtime`，限制缓存目录访问权限，校验每个文件的 SHA-256。若目录包含意外的文件或链接，启动器会停止。关闭程序后可清理运行缓存，下次启动会重新生成。快捷方式图标与还原记录独立保存在用户的 `%LOCALAPPDATA%\LinkEcho\Icons`。
