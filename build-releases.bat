@echo off
setlocal enabledelayedexpansion

set "REPO_DIR=%~dp0"
if "%REPO_DIR:~-1%"=="\" set "REPO_DIR=%REPO_DIR:~0,-1%"
set "RELEASES_DIR=%REPO_DIR%\releases"
set "BIN_NAME=ArtexExplorerCLI"

rem Lista unificada: Windows (MSVC / GNU) e Linux (GNU / musl)
set "TARGETS=x86_64-pc-windows-msvc i686-pc-windows-msvc aarch64-pc-windows-msvc x86_64-pc-windows-gnu x86_64-unknown-linux-gnu x86_64-unknown-linux-musl aarch64-unknown-linux-gnu aarch64-unknown-linux-musl i686-unknown-linux-gnu"

set "CARGO_BIN=%USERPROFILE%\.cargo\bin"
if exist "%CARGO_BIN%" set "PATH=%CARGO_BIN%;%PATH%"

where cargo >nul 2>&1
if errorlevel 1 (
    echo Cargo nao encontrado. Rode install.bat primeiro.
    exit /b 1
)
where rustup >nul 2>&1
if errorlevel 1 (
    echo rustup nao encontrado. Rode install.bat primeiro.
    exit /b 1
)

set "HAS_ZIGBUILD=0"
cargo zigbuild --version >nul 2>&1
if not errorlevel 1 set "HAS_ZIGBUILD=1"

set "HAS_CROSS=0"
where cross >nul 2>&1
if not errorlevel 1 set "HAS_CROSS=1"

if not exist "%RELEASES_DIR%" mkdir "%RELEASES_DIR%"

set "FAILED="
pushd "%REPO_DIR%"
for %%T in (%TARGETS%) do (
    call :build %%T
    if errorlevel 1 set "FAILED=!FAILED! %%T"
)
popd

echo.
if defined FAILED (
    echo Falhou para:%FAILED%
    echo Os demais arquivos estao em: %RELEASES_DIR%
    exit /b 1
)
echo Arquivos gerados em: %RELEASES_DIR%
dir /b "%RELEASES_DIR%"
endlocal
exit /b 0

:build
set "T=%~1"
set "EXT="
set "IS_WIN=0"
set "IS_LINUX=0"
set "IS_GNU=0"

echo %T% | findstr /i "windows" >nul && set "IS_WIN=1" && set "EXT=.exe"
echo %T% | findstr /i "linux" >nul && set "IS_LINUX=1"
echo %T% | findstr /i "gnu" >nul && set "IS_GNU=1"

echo.
echo [%T%] Adicionando alvo...
rustup target add %T%
if errorlevel 1 exit /b 1

echo [%T%] Compilando em modo release...
if "%IS_LINUX%"=="1" (
    if "%HAS_ZIGBUILD%"=="1" (
        cargo zigbuild --release --target %T%
    ) else if "%HAS_CROSS%"=="1" (
        cross build --release --target %T%
    ) else (
        cargo build --release --target %T%
    )
) else if "%IS_GNU%"=="1" (
    if "%HAS_ZIGBUILD%"=="1" (
        cargo zigbuild --release --target %T%
    ) else (
        cargo build --release --target %T%
    )
) else (
    cargo build --release --target %T%
)
if errorlevel 1 exit /b 1

set "OUT=%REPO_DIR%\target\%T%\release\%BIN_NAME%%EXT%"
if not exist "%OUT%" (
    echo [%T%] Binario nao encontrado em: %OUT%
    exit /b 1
)

copy /Y "%OUT%" "%RELEASES_DIR%\ArtexExplorer-%T%%EXT%" >nul
exit /b 0
