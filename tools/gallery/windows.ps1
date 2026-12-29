# Rebuild and capture DBDS examples on Windows. Run from an interactive Windows session.
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../..')).Path
$priorGallery = $env:DBDS_GALLERY
$priorCapture = $env:EFRAME_SCREENSHOT_TO
Push-Location -LiteralPath $root
try {
    New-Item -ItemType Directory -Force -Path 'target/gallery' | Out-Null
    cargo build --locked -p densebench-gpui --example desk --example gpui_monitor
    if ($LASTEXITCODE -ne 0) { throw 'GPUI build failed' }
    cargo build --locked -p densebench-egui --example workbench --example egui_monitor --features eframe/__screenshot
    if ($LASTEXITCODE -ne 0) { throw 'egui build failed' }
    foreach ($scene in @('desk','scope','imu','trace')) {
        & "$PSScriptRoot/gpui.ps1" -Scene $scene
        $env:DBDS_GALLERY = $scene
        $example = if ($scene -eq 'desk') {'workbench'} else {'egui_monitor'}
        $name = if ($scene -eq 'desk') {'egui'} else {"$scene-egui"}
        $env:EFRAME_SCREENSHOT_TO = Join-Path $root "target/gallery/$name.png"
        & "$root/target/debug/examples/$example.exe"
        if ($LASTEXITCODE -ne 0) { throw "Capture failed for $name" }
        Get-Item -LiteralPath $env:EFRAME_SCREENSHOT_TO | Select-Object Name,Length
    }
} finally {
    $env:DBDS_GALLERY = $priorGallery
    $env:EFRAME_SCREENSHOT_TO = $priorCapture
    Pop-Location
}
