@echo off
setlocal enabledelayedexpansion

set "REPO_DIR=%~dp0"
if "%REPO_DIR:~-1%"=="\" set "REPO_DIR=%REPO_DIR:~0,-1%"
set "CARGO_BIN=%USERPROFILE%\.cargo\bin"
if exist "%CARGO_BIN%" set "PATH=%CARGO_BIN%;%PATH%"

where cargo >nul 2>&1
if errorlevel 1 (
    call :install_rust
    if errorlevel 1 exit /b 1
)

echo [1/3] Compilando ArtexExplorerCLI em modo release...
pushd "%REPO_DIR%"
cargo build --release
if errorlevel 1 (
    popd
    echo Erro ao compilar com cargo.
    exit /b 1
)
popd

set "BIN_PATH=%REPO_DIR%\target\release\ArtexExplorerCLI.exe"
if not exist "%BIN_PATH%" (
    echo Binario nao encontrado em: %BIN_PATH%
    exit /b 1
)

set "INSTALL_DIR=%LOCALAPPDATA%\ArtexExplorer\bin"
set "LINK_PATH=%INSTALL_DIR%\ArtexExplorer.exe"

if not exist "%INSTALL_DIR%" mkdir "%INSTALL_DIR%"
if exist "%LINK_PATH%" del /f /q "%LINK_PATH%"

echo [2/3] Criando link para %LINK_PATH%...
mklink "%LINK_PATH%" "%BIN_PATH%" >nul 2>&1
if errorlevel 1 (
    mklink /H "%LINK_PATH%" "%BIN_PATH%" >nul 2>&1
    if errorlevel 1 (
        copy /Y "%BIN_PATH%" "%LINK_PATH%" >nul
        echo Aviso: sem permissao para link simbolico/hardlink; binario copiado para %LINK_PATH%.
    ) else (
        echo Hardlink criado: %LINK_PATH% -^> %BIN_PATH%
    )
) else (
    echo Link simbolico criado: %LINK_PATH% -^> %BIN_PATH%
)

echo [3/3] Verificando PATH do usuario...
powershell -NoProfile -Command "$dir = '%INSTALL_DIR%'; $p = [Environment]::GetEnvironmentVariable('Path', 'User'); if (-not $p) { $p = '' }; $parts = $p.Split(';') | Where-Object { $_ -ne '' }; if ($parts -notcontains $dir) { $newPath = ($parts + $dir) -join ';'; [Environment]::SetEnvironmentVariable('Path', $newPath, 'User'); Write-Host 'Adicionado ao PATH do usuario:' $dir } else { Write-Host 'Ja esta no PATH do usuario:' $dir }"

echo.
echo Instalacao concluida! Reabra o terminal e execute: ArtexExplorer
endlocal
exit /b 0

:install_rust
echo Cargo nao encontrado. Instalando Rust automaticamente...
set "RUSTUP_URL=https://win.rustup.rs/x86_64"
if /i "%PROCESSOR_ARCHITECTURE%"=="ARM64" set "RUSTUP_URL=https://win.rustup.rs/aarch64"
if /i "%PROCESSOR_ARCHITECTURE%"=="x86" if not defined PROCESSOR_ARCHITEW6432 set "RUSTUP_URL=https://win.rustup.rs/i686"
set "RUSTUP_EXE=%TEMP%\rustup-init.exe"

powershell -NoProfile -Command "try { [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; Invoke-WebRequest -UseBasicParsing '%RUSTUP_URL%' -OutFile '%RUSTUP_EXE%' } catch { exit 1 }"
if errorlevel 1 goto :rust_download_fail

"%RUSTUP_EXE%" -y
if errorlevel 1 goto :rust_install_fail

rem O Rust no Windows precisa do linker do Visual Studio Build Tools (C++)
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
set "HAS_VC="
if exist "%VSWHERE%" for /f "usebackq delims=" %%i in (`"%VSWHERE%" -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "HAS_VC=1"
if defined HAS_VC goto :vc_ok

echo Instalando Visual Studio Build Tools (C++)... isso pode demorar.
where winget >nul 2>&1
if errorlevel 1 goto :no_winget
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --accept-package-agreements --accept-source-agreements --override "--passive --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
goto :vc_ok

:no_winget
echo Aviso: winget nao encontrado. Instale manualmente o "Build Tools for Visual Studio" com C++:
echo https://visualstudio.microsoft.com/visual-cpp-build-tools/

:vc_ok
if exist "%CARGO_BIN%" set "PATH=%CARGO_BIN%;%PATH%"
where cargo >nul 2>&1
if errorlevel 1 goto :rust_install_fail
exit /b 0

:rust_download_fail
echo Erro ao baixar o rustup. Verifique sua conexao ou instale em https://rustup.rs/
exit /b 1

:rust_install_fail
echo Erro ao instalar o Rust. Instale manualmente em https://rustup.rs/
exit /b 1