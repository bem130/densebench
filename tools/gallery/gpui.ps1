# Capture only the client area of the example created here.
param([ValidateSet('desk','scope','imu','trace')][string]$Scene = 'desk')
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../..')).Path
$program = Join-Path $root $(if ($Scene -eq 'desk') {'target/debug/examples/desk.exe'} else {'target/debug/examples/gpui_monitor.exe'})
$output = Join-Path $root $(if ($Scene -eq 'desk') {'target/gallery/gpui.png'} else {"target/gallery/$Scene-gpui.png"})
$title = if ($Scene -eq 'desk') {'Densebench / GPUI'} else {'Densebench / GPUI monitor'}
New-Item -ItemType Directory -Force -Path (Join-Path $root 'target/gallery') | Out-Null
Add-Type -AssemblyName System.Drawing
if (-not ('DeskPreview' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class DeskPreview {
    [StructLayout(LayoutKind.Sequential)]
    public struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string name);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int width, int height, uint flags);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out Rect r);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint id);
}
'@
}
$previousGallery = $env:DBDS_GALLERY
$previousComposition = $env:GPUI_DISABLE_DIRECT_COMPOSITION
$env:DBDS_GALLERY = $Scene
$env:GPUI_DISABLE_DIRECT_COMPOSITION = '1'
$app = Start-Process -FilePath $program -PassThru -WindowStyle Hidden -RedirectStandardError (Join-Path $root 'target/gpui-preview.err') -RedirectStandardOutput (Join-Path $root 'target/gpui-preview.log')
try {
    for ($i = 0; $i -lt 160; $i++) {
        Start-Sleep -Milliseconds 100
        $app.Refresh()
        if ($app.HasExited) { throw "Example exited with code $($app.ExitCode)" }
        $hwnd = [DeskPreview]::FindWindow('Zed::Window', $title)
        if ($hwnd -ne [IntPtr]::Zero) { break }
    }
    $owner = [uint32]0
    [void][DeskPreview]::GetWindowThreadProcessId($hwnd, [ref]$owner)
    if ($owner -ne $app.Id) { throw "No preview window $($app.MainWindowTitle) $($app.MainWindowHandle)" }
    # The compositor needs a mapped window. Keep this example below other windows without focus.
    [void][DeskPreview]::SetWindowPos($hwnd, [IntPtr]1, 0, 0, 0, 0, 0x53)
    Start-Sleep -Milliseconds 1250
    $rect = [DeskPreview+Rect]::new()
    if (![DeskPreview]::GetClientRect($hwnd, [ref]$rect)) { throw 'No client area' }
    $image = [System.Drawing.Bitmap]::new($rect.Right, $rect.Bottom, [System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
    try {
        $context = [System.Drawing.Graphics]::FromImage($image)
        $dc = $context.GetHdc()
        try {
            if (![DeskPreview]::PrintWindow($hwnd, $dc, 3)) { throw 'No frame' }
        } finally {
            $context.ReleaseHdc($dc)
            $context.Dispose()
        }
        $populated = $false
        for ($x = 0; $x -lt $rect.Right; $x++) {
            if ($image.GetPixel($x, 12).GetBrightness() -gt 0.25) { $populated = $true; break }
        }
        if (!$populated) { throw 'Empty client frame' }
        $image.Save($output, [System.Drawing.Imaging.ImageFormat]::Png)
        Get-Item -LiteralPath $output | Select-Object Name,Length
    } finally {
        $image.Dispose()
    }
} finally {
    $env:DBDS_GALLERY = $previousGallery
    $env:GPUI_DISABLE_DIRECT_COMPOSITION = $previousComposition
    if (!$app.HasExited) {
        [void]$app.CloseMainWindow()
        if (!$app.WaitForExit(3000)) { $app.Kill() }
    }
}
