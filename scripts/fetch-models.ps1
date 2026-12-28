[CmdletBinding()]
param(
    [switch]$Force
)

$ErrorActionPreference = 'Stop'

$TinyAsrCommit = '39021c5372df3d311c9968583c60331e03ab097b'
$GitHubBaseUrl = "https://raw.githubusercontent.com/dkaraush/tinyasr/$TinyAsrCommit"
$HfModelsBaseUrl = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models"
$RepoRoot = Split-Path -Parent $PSScriptRoot

$ModelsDir = Join-Path $RepoRoot 'assets\models'
$VendorDir = Join-Path $RepoRoot 'vendor\tinyasr'
$VendorSrcDir = Join-Path $VendorDir 'src'
$VendorLidDir = Join-Path $VendorSrcDir 'lid'

New-Item -ItemType Directory -Force -Path $ModelsDir | Out-Null
New-Item -ItemType Directory -Force -Path $VendorSrcDir | Out-Null
New-Item -ItemType Directory -Force -Path $VendorLidDir | Out-Null

function Test-GzipFile {
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return $false
    }
    $fs = [System.IO.File]::OpenRead($Path)
    try {
        if ($fs.Length -lt 2) { return $false }
        $b0 = $fs.ReadByte()
        $b1 = $fs.ReadByte()
        return ($b0 -eq 0x1F -and $b1 -eq 0x8B)
    } finally {
        $fs.Dispose()
    }
}

function Download-Url {
    param(
        [string]$Url,
        [string]$Destination
    )
    $ProgressPreference = 'SilentlyContinue'
    if (Get-Command curl.exe -ErrorAction SilentlyContinue) {
        & curl.exe -fsSL --retry 3 -o $Destination $Url
        if ($LASTEXITCODE -ne 0) {
            Remove-Item -LiteralPath $Destination -Force -ErrorAction SilentlyContinue
            throw "curl failed ($LASTEXITCODE) for $Url"
        }
    } else {
        Invoke-WebRequest -UseBasicParsing -Uri $Url -OutFile $Destination
    }
}

function Get-ModelAsset {
    param(
        [string]$FileName,
        [string]$Destination,
        [long]$ExpectedMinBytes
    )

    if ((-not $Force) -and (Test-Path -LiteralPath $Destination -PathType Leaf)) {
        $len = (Get-Item -LiteralPath $Destination).Length
        if ($len -ge $ExpectedMinBytes -and (Test-GzipFile -Path $Destination)) {
            Write-Host "[skip] $Destination ($len bytes)"
            return
        }
    }

    $urls = @(
        "$HfModelsBaseUrl/$FileName",
        "$GitHubBaseUrl/models/$FileName"
    )
    $tmp = "$Destination.tmp"
    foreach ($url in $urls) {
        Write-Host "[fetch] $url -> $Destination"
        try {
            Download-Url -Url $url -Destination $tmp
            $len = (Get-Item -LiteralPath $tmp).Length
            if ($len -lt $ExpectedMinBytes) {
                throw "Downloaded file too small ($len bytes)"
            }
            if (-not (Test-GzipFile -Path $tmp)) {
                throw "Downloaded file is not a valid gzip archive (possible LFS pointer)"
            }
            Move-Item -LiteralPath $tmp -Destination $Destination -Force
            return
        } catch {
            Write-Warning "Failed from $url : $_"
            Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue
        }
    }
    throw "Unable to download valid gzip model $FileName from any source."
}

function Get-SourceAsset {
    param(
        [string]$RelativeUrl,
        [string]$Destination,
        [long]$ExpectedMinBytes = 50
    )

    if ((-not $Force) -and (Test-Path -LiteralPath $Destination -PathType Leaf)) {
        $len = (Get-Item -LiteralPath $Destination).Length
        if ($len -ge $ExpectedMinBytes) {
            Write-Host "[skip] $Destination ($len bytes)"
            return
        }
    }

    $url = "$GitHubBaseUrl/$RelativeUrl"
    Write-Host "[fetch] $url -> $Destination"
    $tmp = "$Destination.tmp"
    Download-Url -Url $url -Destination $tmp
    $len = (Get-Item -LiteralPath $tmp).Length
    if ($len -lt $ExpectedMinBytes) {
        Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue
        throw "Downloaded file too small ($len bytes): $url"
    }
    Move-Item -LiteralPath $tmp -Destination $Destination -Force
}

# 1. Базовые встроенные модели (en-ru-uk + Silero VAD + tinylid + tinypar)
Get-ModelAsset -FileName 'en-ru-uk.tzf.gz' -Destination (Join-Path $ModelsDir 'en-ru-uk.tzf.gz') -ExpectedMinBytes 30000000
Get-ModelAsset -FileName 'silero_vad.onnx.gz' -Destination (Join-Path $ModelsDir 'silero_vad.onnx.gz') -ExpectedMinBytes 1000000
Get-ModelAsset -FileName 'tinylid.bin.gz' -Destination (Join-Path $ModelsDir 'tinylid.bin.gz') -ExpectedMinBytes 3000000
Get-ModelAsset -FileName 'tinypar.tpar.gz' -Destination (Join-Path $ModelsDir 'tinypar.tpar.gz') -ExpectedMinBytes 500000

# 2. Исходный код библиотеки tinyasr v10 (zero dependencies, GPL-3.0-or-later)
Get-SourceAsset -RelativeUrl 'Cargo.toml' -Destination (Join-Path $VendorDir 'Cargo.toml')
Get-SourceAsset -RelativeUrl 'LICENSE' -Destination (Join-Path $VendorDir 'LICENSE')

$srcFiles = @(
    'compat.rs',
    'context.rs',
    'fbank.rs',
    'ffi.rs',
    'file.rs',
    'kernels.rs',
    'lib.rs',
    'model.rs',
    'no_std_runtime.rs',
    'onnx.rs',
    'par.rs',
    'pool.rs',
    'session.rs',
    'text.rs',
    'tinypar.rs',
    'vad.rs',
    'zapformer.rs'
)

foreach ($file in $srcFiles) {
    Get-SourceAsset -RelativeUrl "src/$file" -Destination (Join-Path $VendorSrcDir $file)
}

$lidFiles = @(
    'mod.rs',
    'ffi.rs',
    'gemm.rs'
)

foreach ($file in $lidFiles) {
    Get-SourceAsset -RelativeUrl "src/lid/$file" -Destination (Join-Path $VendorLidDir $file)
}

Write-Host "Done: tinyasr v10 ($TinyAsrCommit) and base models are ready."
