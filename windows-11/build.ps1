# Builds MistralShell.exe.   .\build.ps1 [-Repo owner/name] [-Mingw C:\path\to\llvm-mingw] [-Dev]
param([string]$Repo = $env:MISTRAL_REPO, [string]$Mingw = $env:LLVM_MINGW, [switch]$Dev)
Set-Location $PSScriptRoot
if (-not $Mingw) { $Mingw = Get-ChildItem "$PSScriptRoot\llvm-mingw*", "$env:USERPROFILE\.rust-tools\llvm-mingw*", 'C:\llvm-mingw*' -Directory -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName }
$cc = "$Mingw\bin\x86_64-w64-mingw32-clang.exe"
if (-not $Mingw -or -not (Test-Path $cc)) { Write-Host 'llvm-mingw not found. Unpack it next to this script (see README.md) or pass -Mingw <folder>.'; exit 1 }
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH" }
$env:LLVM_MINGW = $Mingw; $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER = $cc
if ($Repo) { $env:MISTRAL_REPO = $Repo } else { Remove-Item Env:MISTRAL_REPO -ErrorAction SilentlyContinue; Write-Host 'No -Repo given: this build will not look for updates.' }
# the exe must not carry folder names (and so the user name) of the PC that built it
$env:CARGO_ENCODED_RUSTFLAGS = @('-C', 'target-feature=+crt-static', "--remap-path-prefix=$env:USERPROFILE=~", "--remap-path-prefix=$PSScriptRoot=.") -join [char]0x1f
if ($Dev) { cargo build } else { cargo build --release }
$code = $LASTEXITCODE; if ($code -eq 0) { Write-Host "Ready: target\x86_64-pc-windows-gnullvm\$(if ($Dev) {'debug'} else {'release'})\MistralShell.exe" }; exit $code
