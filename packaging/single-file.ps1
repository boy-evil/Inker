# Requires PowerShell 7, Windows SDK (MakePri/mt) and the .NET Framework compiler.
[CmdletBinding()]
param(
    [string] $RuntimeDir = "$PSScriptRoot\..\target\portable",
    [string] $App = "$PSScriptRoot\..\target\release\LinkEcho.exe",
    [string] $OutputFile = "$PSScriptRoot\..\target\LinkEcho-2.0-Miuix-x64.exe"
)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path "$PSScriptRoot\..").Path
$RuntimeDir = (Resolve-Path -LiteralPath $RuntimeDir).Path
$App = (Resolve-Path -LiteralPath $App).Path
$OutputFile = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputFile)
if ($OutputFile -eq $App) { throw 'Choose a different output path from the input executable.' }
$sdk = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin\*\x64\makepri.exe' |
    Sort-Object { [version]$_.Directory.Parent.Name } -Descending | Select-Object -First 1
if (!$sdk) { throw 'Windows SDK MakePri.exe not found.' }
$compiler = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
$work = (New-Item -ItemType Directory -Force -Path "$repo\target\single-file").FullName

function Invoke-PriTool {
    $messages = & $sdk.FullName @args
    if ($LASTEXITCODE) { throw (($messages -join [Environment]::NewLine) -replace '\x00', '') }
}

function Write-BilingualIndex([string] $Name) {
    # Detailed dumps preserve the binary XBF templates. The priinfo indexer
    # requires the .pri.xml suffix and silently ignores plain .xml files.
    $inputXml = "$work\languages.pri.xml"
    $result = "$work\$Name"
    Invoke-PriTool dump /if "$RuntimeDir\$Name" /dt detailed /of $inputXml /o
    $xml = [xml]::new()
    $xml.PreserveWhitespace = $true
    $xml.Load($inputXml)
    $map = $xml.PriInfo.ResourceMap
    $other = '//Candidate[QualifierSet/Qualifier[@name="Language" and @value!="EN-US" and @value!="ZH-CN"]]'
    foreach ($candidate in $xml.SelectNodes($other)) {
        [void]$candidate.ParentNode.RemoveChild($candidate)
    }
    $xml.Save($inputXml)
    Invoke-PriTool new /pr $work /cf "$work\config.xml" /of $result /in $map.name /o
    Invoke-PriTool dump /if $result /dt detailed /of "$work\check.xml" /o
    $check = [xml]::new()
    $check.Load("$work\check.xml")
    $languages = $check.SelectNodes('/PriInfo/QualifierInfo/Qualifiers/Qualifier[@name="Language"]')
    if (($languages.value | Sort-Object -Unique) -join ',' -ne 'EN-US,ZH-CN' -or
        $check.SelectNodes('//NamedResource').Count -ne $xml.SelectNodes('//NamedResource').Count -or
        $check.SelectNodes('//Candidate').Count -ne $xml.SelectNodes('//Candidate').Count -or
        $check.SelectNodes('//Base64Value').Count -ne $xml.SelectNodes('//Base64Value').Count) {
        throw "Incomplete resource index: $Name"
    }
    return $result
}

& "$($sdk.DirectoryName)\mt.exe" -nologo "-inputresource:$App;#1" "-out:$work\app.manifest"
if ($LASTEXITCODE) { throw 'Cannot read the application manifest.' }
$manifest = Get-Content -Raw -LiteralPath "$work\app.manifest"
if ($manifest -notmatch 'Microsoft.UI.Xaml.Application' -or $manifest -notmatch 'requireAdministrator') {
    throw 'Build the portable Release executable with LINKECHO_RUNTIME_MANIFEST first.'
}

@'
<resources targetOsVersion="10.0.0" majorVersion="1">
  <index root="\" startIndexAt="languages.pri.xml">
    <default><qualifier name="Language" value="en-US"/></default>
    <indexer-config type="priinfo" emitStrings="true" emitPaths="true" emitEmbeddedData="true"/>
  </index>
</resources>
'@ | Set-Content -Encoding utf8NoBOM "$work\config.xml"

# Explicit inputs prevent unrelated executables and extra locale folders from
# getting picked up when the runtime directory contains the full SDK.
$files = [ordered]@{ 'LinkEcho.exe' = $App; 'LICENSE' = "$repo\LICENSE" }
$runtimeFiles = @(
    'CoreMessagingXP.dll', 'dcompi.dll', 'dwmcorei.dll', 'DwmSceneI.dll', 'DWriteCore.dll',
    'marshal.dll', 'Microsoft.DirectManipulation.dll', 'Microsoft.Graphics.Imaging.dll',
    'Microsoft.InputStateManager.dll', 'Microsoft.Internal.FrameworkUdk.dll',
    'Microsoft.UI.Composition.OSSupport.dll', 'Microsoft.UI.dll', 'Microsoft.UI.Input.dll',
    'Microsoft.UI.Windowing.Core.dll', 'Microsoft.UI.Windowing.dll', 'Microsoft.UI.Xaml.Controls.dll',
    'Microsoft.ui.xaml.dll', 'Microsoft.UI.Xaml.Internal.dll', 'Microsoft.UI.Xaml.Phone.dll',
    'Microsoft.ui.xaml.resources.19h1.dll', 'Microsoft.ui.xaml.resources.common.dll',
    'Microsoft.Windows.ApplicationModel.Resources.dll', 'microsoft.windowsappruntime.bootstrap.dll',
    'Microsoft.WindowsAppRuntime.dll', 'MRM.dll', 'SessionHandleIPCProxyStub.dll', 'WinUIEdit.dll',
    'wuceffectsi.dll', 'Microsoft.UI.Xaml/Assets/map.html', 'Microsoft.UI.Xaml/Assets/NoiseAsset_256x256_PNG.png'
)
foreach ($locale in 'zh-CN', 'en-US') {
    $runtimeFiles += "$locale/Microsoft.ui.xaml.dll.mui", "$locale/Microsoft.UI.Xaml.Phone.dll.mui"
}
foreach ($name in $runtimeFiles) { $files[$name] = Join-Path $RuntimeDir $name }
foreach ($name in 'Microsoft.UI.pri','Microsoft.UI.Xaml.Controls.pri','Microsoft.WindowsAppRuntime.pri','resources.pri') {
    $files[$name] = Write-BilingualIndex $name
}

$hashes = [Collections.Generic.List[string]]::new()
$stream = [IO.File]::Create("$work\runtime.zip")
try {
    $archive = [IO.Compression.ZipArchive]::new($stream, [IO.Compression.ZipArchiveMode]::Create)
    foreach ($pair in $files.GetEnumerator()) {
        $hash = (Get-FileHash -LiteralPath $pair.Value -Algorithm SHA256).Hash
        $hashes.Add("$hash $($pair.Key)")
        $entry = $archive.CreateEntry($pair.Key, [IO.Compression.CompressionLevel]::Optimal)
        $entry.LastWriteTime = [DateTimeOffset]::new(2000,1,1,0,0,0,[TimeSpan]::Zero)
        $inputStream = [IO.File]::OpenRead($pair.Value)
        $outputStream = $entry.Open()
        try { $inputStream.CopyTo($outputStream) }
        finally { $inputStream.Dispose(); $outputStream.Dispose() }
    }
} finally {
    if ($archive) { $archive.Dispose() }
    $stream.Dispose()
}
$hashes | Set-Content -LiteralPath "$work\files.sha256" -Encoding utf8NoBOM
& $compiler /nologo /target:winexe /platform:x64 /optimize+ /codepage:65001 /r:System.IO.Compression.dll `
    /r:System.Windows.Forms.dll "/win32icon:$repo\assets\logo.ico" "/win32manifest:$repo\assets\app.manifest" `
    "/resource:$work\runtime.zip,runtime.zip" "/resource:$work\files.sha256,files.sha256" `
    "/out:$OutputFile" "$PSScriptRoot\Launcher.cs"
if ($LASTEXITCODE) { throw 'Launcher compilation failed.' }
& $compiler /nologo /platform:x64 "/out:$work\Verify.exe" "$PSScriptRoot\Verify.cs"
if ($LASTEXITCODE) { throw 'Verification tool compilation failed.' }
& "$work\Verify.exe" $OutputFile
if ($LASTEXITCODE) { throw 'Single-file bundle verification failed.' }
Get-Item -LiteralPath $OutputFile | Select-Object FullName, Length
