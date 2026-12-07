param(
    [Parameter(Mandatory)] [uri] $AppUrl,
    [string] $OutputZip
)

$ErrorActionPreference = 'Stop'
if (!$AppUrl.IsAbsoluteUri -or $AppUrl.UserInfo -or
    ($AppUrl.Scheme -ne 'https' -and !($AppUrl.Scheme -eq 'http' -and $AppUrl.IsLoopback))) {
    throw 'AppUrl must be an absolute HTTPS or HTTP loopback URL without credentials.'
}

if (!$OutputZip) { $OutputZip = Join-Path $PSScriptRoot '..\app\downloads\aymmora-windows-x64.zip' }
$outputPath = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputZip)
$temp = Join-Path ([IO.Path]::GetTempPath()) ('aymmora-build-' + [guid]::NewGuid())
$sdk = Join-Path $temp 'sdk'
$package = Join-Path $temp 'package'
$framework = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319'
$webviewVersion = '1.0.4370.26'
$nupkg = "microsoft.web.webview2.$webviewVersion.nupkg"
$appIcon = Join-Path $PSScriptRoot '..\app\icons\icon-192.png'
$largeIcon = Join-Path $PSScriptRoot '..\app\icons\icon-512.png'

function Write-ExecutableIcon([string] $Source, [string] $Destination) {
    Add-Type -AssemblyName System.Drawing
    $sourceImage = [Drawing.Image]::FromFile($Source)
    $writer = [IO.BinaryWriter]::new([IO.File]::Create($Destination))
    try {
        $sizes = 16, 20, 24, 32, 40, 48, 64, 256
        $writer.Write([uint16]0)
        $writer.Write([uint16]1) # ICO file type
        $writer.Write([uint16]$sizes.Count)
        $offset = 6 + 16 * $sizes.Count
        $images = foreach ($size in $sizes) {
            $bitmap = [Drawing.Bitmap]::new($size, $size)
            $graphics = [Drawing.Graphics]::FromImage($bitmap)
            $png = [IO.MemoryStream]::new()
            try {
                $graphics.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
                $graphics.DrawImage($sourceImage, 0, 0, $size, $size)
                $bitmap.Save($png, [Drawing.Imaging.ImageFormat]::Png)
                $pngBytes = $png.ToArray()
                # ICO stores 256 as zero in its one-byte width and height fields.
                $writer.Write([byte]($size % 256))
                $writer.Write([byte]($size % 256))
                $writer.Write([uint16]0)
                $writer.Write([uint16]1)
                $writer.Write([uint16]32)
                $writer.Write([uint32]$pngBytes.Length)
                $writer.Write([uint32]$offset)
                $offset += $pngBytes.Length
                ,$pngBytes
            }
            finally {
                $png.Dispose()
                $graphics.Dispose()
                $bitmap.Dispose()
            }
        }
        foreach ($bytes in $images) { $writer.Write([byte[]]$bytes) }
    }
    finally {
        $writer.Dispose()
        $sourceImage.Dispose()
    }
}

try {
    New-Item -ItemType Directory -Path $package -Force | Out-Null
    $sdkZip = Join-Path $temp 'webview2.zip'
    Invoke-WebRequest -UseBasicParsing -Uri "https://api.nuget.org/v3-flatcontainer/microsoft.web.webview2/$webviewVersion/$nupkg" -OutFile $sdkZip
    Expand-Archive -LiteralPath $sdkZip -DestinationPath $sdk
    $managed = Join-Path $sdk 'lib\net462'
    $core = Join-Path $managed 'Microsoft.Web.WebView2.Core.dll'
    $wpf = Join-Path $managed 'Microsoft.Web.WebView2.Wpf.dll'
    $loader = Join-Path $sdk 'runtimes\win-x64\native\WebView2Loader.dll'
    $urlFile = Join-Path $temp 'app-url.txt'
    [IO.File]::WriteAllText($urlFile, $AppUrl.AbsoluteUri)
    $exeIcon = Join-Path $temp 'aymmora.ico'
    Write-ExecutableIcon -Source $largeIcon -Destination $exeIcon

    $exe = Join-Path $package 'Aymmora.exe'
    $references = @('WindowsBase.dll', 'PresentationCore.dll', 'PresentationFramework.dll' |
        ForEach-Object { '/reference:' + (Join-Path $framework ('WPF\' + $_)) })
    $references += '/reference:System.Xaml.dll', '/reference:System.Drawing.dll', '/reference:System.Web.Extensions.dll', "/reference:$core", "/reference:$wpf"
    & (Join-Path $framework 'csc.exe') /nologo /target:winexe /platform:x64 /optimize+ /codepage:65001 @references `
        "/win32icon:$exeIcon" "/resource:$urlFile,AppUrl" "/resource:$appIcon,AppIcon" "/out:$exe" `
        (Join-Path $PSScriptRoot 'Aymmora.cs')
    if ($LASTEXITCODE -ne 0) { throw 'Aymmora desktop compilation failed.' }

    Copy-Item -LiteralPath $core, $wpf, $loader -Destination $package
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot '..\LICENSE') -Destination $package
    Get-ChildItem -LiteralPath $sdk -File -Filter '*License*' | Copy-Item -Destination $package
    $builtZip = Join-Path $temp 'aymmora-windows-x64.zip'
    Compress-Archive -Path (Join-Path $package '*') -DestinationPath $builtZip
    New-Item -ItemType Directory -Path (Split-Path -Parent $outputPath) -Force | Out-Null
    Copy-Item -LiteralPath $builtZip -Destination $outputPath -Force
    Write-Output $outputPath
}
finally {
    if (Test-Path -LiteralPath $temp) {
        $resolvedTemp = (Resolve-Path -LiteralPath $temp).ProviderPath
        if ($resolvedTemp -eq $temp) { Remove-Item -LiteralPath $resolvedTemp -Recurse -Force }
    }
}
