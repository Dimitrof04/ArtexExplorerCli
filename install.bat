@echo off
setlocal enabledelayedexpansion

set "REPO_DIR=%~dp0"
if "%REPO_DIR:~-1%"=="\" set "REPO_DIR=%REPO_DIR:~0,-1%"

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
Erase "%LINK_PATH%" >nul 2>&1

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
