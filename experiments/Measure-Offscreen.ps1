param(
    [ValidateRange(1, 600)] [int]$Seconds = 60,
    [string]$Output = (Join-Path $PSScriptRoot '../target/offscreen')
)
$ErrorActionPreference = 'Stop'
$options = New-Object System.CodeDom.Compiler.CompilerParameters
$options.CompilerOptions = '/optimize'
[void]$options.ReferencedAssemblies.Add('System.Drawing.dll')
[void]$options.ReferencedAssemblies.Add('System.dll')
Add-Type -Path (Join-Path $PSScriptRoot 'Offscreen.cs') -CompilerParameters $options
$folder = (New-Item -ItemType Directory -Force -Path $Output).FullName
$image = (Resolve-Path (Join-Path $PSScriptRoot '../assets/sample/welcome.png')).Path
[Offscreen]::Run(1280, 720, $Seconds, $image, $folder)
[Offscreen]::Run(1920, 1080, $Seconds, $image, $folder)
