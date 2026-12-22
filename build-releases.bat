@echo off
setlocal enabledelayedexpansion

set "REPO_DIR=%~dp0"
if "%REPO_DIR:~-1%"=="\" set "REPO_DIR=%REPO_DIR:~0,-1%"
set "RELEASES_DIR=%REPO_DIR%\releases"
set "LOG_DIR=%RELEASES_DIR%\logs"
set "BIN_NAME=ArtexExplorerCLI"
set "TARGETS=x86_64-pc-windows-msvc i686-pc-windows-msvc aarch64-pc-windows-msvc x86_64-pc-windows-gnu x86_64-unknown-linux-gnu x86_64-unknown-linux-musl aarch64-unknown-linux-gnu aarch64-unknown-linux-musl i686-unknown-linux-gnu"
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"

where cargo >nul 2>&1
if errorlevel 1 echo ERRO: cargo nao encontrado.& exit /b 1
where rustup >nul 2>&1
if errorlevel 1 echo ERRO: rustup nao encontrado.& exit /b 1

cargo zigbuild --version >nul 2>&1
if errorlevel 1 cargo install --locked cargo-zigbuild
cargo zigbuild --version >nul 2>&1
if errorlevel 1 echo ERRO: falha ao instalar cargo-zigbuild.& exit /b 1

rem Zig: usa o do sistema; se nao existir, instala localmente em .tools
where zig >nul 2>&1
if not errorlevel 1 goto zig_ok
set "VENV=%REPO_DIR%\.tools\zig"
set "CARGO_ZIGBUILD_ZIG_PATH=%REPO_DIR%\.tools\zig\Lib\site-packages\ziglang\zig.exe"
if exist "%CARGO_ZIGBUILD_ZIG_PATH%" goto zig_ok
python -m venv "%VENV%"
"%VENV%\Scripts\python.exe" -m pip install ziglang
if not exist "%CARGO_ZIGBUILD_ZIG_PATH%" echo ERRO: instale o Zig ou o Python.& exit /b 1
:zig_ok

if not exist "%LOG_DIR%" mkdir "%LOG_DIR%"
set "FAILED="
set /a OK=0, TOTAL=0
pushd "%REPO_DIR%"
for %%T in (%TARGETS%) do (
    set /a TOTAL+=1
    echo.
    echo ===== %%T =====
    call :build %%T > "%LOG_DIR%\%%T.log" 2>&1
    if errorlevel 1 (
        set "FAILED=!FAILED! %%T"
        type "%LOG_DIR%\%%T.log"
    ) else (
        set /a OK+=1
        echo OK
    )
)
popd

echo.
echo Sucesso: %OK%/%TOTAL%
if defined FAILED (
    echo Falhou para:%FAILED%
    echo Logs em: %LOG_DIR%
    echo Para alvos msvc, instale no Visual Studio Build Tools:
    echo   "MSVC x64/x86", "MSVC ARM64", "Windows SDK" e "C++ Clang tools"
    exit /b 1
)
dir /b "%RELEASES_DIR%"
exit /b 0

:build
set "T=%~1"
set "EXT="
echo %T%| findstr "windows" >nul && set "EXT=.exe"
rustup target add %T%
if errorlevel 1 exit /b 1
echo %T%| findstr "msvc" >nul
if errorlevel 1 (
    cargo zigbuild --release --target %T%
) else (
    cargo build --release --target %T%
)
if errorlevel 1 exit /b 1
copy /Y "%REPO_DIR%\target\%T%\release\%BIN_NAME%%EXT%" "%RELEASES_DIR%\ArtexExplorer-%T%%EXT%" >nul
exit /b %errorlevel%