$ErrorActionPreference = "Stop"
$root = (Resolve-Path "$PSScriptRoot/../..").Path
$out = Join-Path $root "build/release"
New-Item -ItemType Directory -Force $out | Out-Null
$compiler = "$env:WINDIR/Microsoft.NET/Framework64/v4.0.30319/csc.exe"
$references = @("/r:System.Net.Http.dll", "/r:System.IO.Compression.dll", "/r:System.IO.Compression.FileSystem.dll")
& $compiler /nologo /optimize+ /target:winexe /platform:anycpu /codepage:65001 @references `
    "/win32icon:$root\packages\installer\resources\icons\icon.ico" `
    "/out:$out\UMTLAUNCHER-Portable.exe" "$PSScriptRoot\Launcher.cs"
if ($LASTEXITCODE) { throw "Launcher compilation failed." }
Get-FileHash -LiteralPath "$out\UMTLAUNCHER-Portable.exe"
