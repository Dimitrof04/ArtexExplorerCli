@echo off
rem Instalador do ArtexExplorer (Windows)
rem uso: install.bat [--AutoInstall]

rem roda a partir do TEMP, pois o git pull pode alterar este arquivo
if "%~1"=="--run" goto :start
copy /y "%~f0" "%TEMP%\artex_install.bat" >nul
"%TEMP%\artex_install.bat" --run %*

:start
setlocal
set "AUTO="
for %%a in (%*) do if /i "%%~a"=="--AutoInstall" set "AUTO=1"
title ArtexExplorer Installer
set "REPO_URL=https://github.com/Dimitrof04/ArtexExplorerCli.git"
set "LOG=%TEMP%\artex-install.log"
set "ROOT=%LOCALAPPDATA%\ArtexExplorer"
set "CARGO_BIN=%USERPROFILE%\.cargo\bin"
type nul >"%LOG%"
call :refresh_path

set "HAS_WINGET="
set "HAS_CURL="
where winget >nul 2>&1 && set "HAS_WINGET=1"
where curl.exe >nul 2>&1 && set "HAS_CURL=1"
if not defined HAS_WINGET if not defined HAS_CURL goto :no_tools

if not defined AUTO goto :menu_rust
rem --AutoInstall: git + cargo + cava, sem perguntas
set "RUST=cargo"
set "METHOD=curl"
if defined HAS_WINGET set "METHOD=winget"
set "CAVA=1"
goto :install_start

:menu_rust
call :header
echo   O que voce quer instalar?
echo   [x] git (obrigatorio)
echo.
echo   1) git + cargo
echo   2) git + rustup
echo   0) Sair
echo.
choice /c 120 /n /m "  Escolha: "
if errorlevel 3 exit /b 0
set "RUST=cargo"
if errorlevel 2 set "RUST=rustup"

:menu_method
call :header
echo   Como voce quer instalar?
echo.
if defined HAS_WINGET echo   1) winget
if not defined HAS_WINGET echo   -) winget (nao encontrado)
if defined HAS_CURL echo   2) curl.exe
if not defined HAS_CURL echo   -) curl.exe (nao encontrado)
echo   0) Sair
echo.
choice /c 120 /n /m "  Escolha: "
if errorlevel 3 exit /b 0
if errorlevel 2 goto :use_curl
if not defined HAS_WINGET goto :menu_method
set "METHOD=winget"
goto :install

:use_curl
if not defined HAS_CURL goto :menu_method
set "METHOD=curl"

:install
echo.
set "CAVA="
choice /c SN /n /m "  Instalar o cava (visualizador de audio, opcional)? [S/N] "
if errorlevel 2 goto :install_start
set "CAVA=1"
:install_start
call :header
echo   [ .. ] Instalando git...
call :git_%METHOD%
call :refresh_path
where git >nul 2>&1
if errorlevel 1 goto :fail_git
echo   [ OK ] git

rem no modo automatico, aproveita o cargo que ja existe
if defined AUTO cargo --version >nul 2>&1 && goto :have_rust
echo   [ .. ] Instalando %RUST%...
call :rust_%METHOD%
call :refresh_path
if "%RUST%"=="rustup" rustup default stable >>"%LOG%" 2>&1
where cargo >nul 2>&1
if errorlevel 1 goto :fail_rust
echo   [ OK ] %RUST%
goto :tools
:have_rust
echo   [ OK ] cargo (ja instalado)

:tools
call :build_tools

if not defined CAVA goto :project
echo   [ .. ] Instalando cava (opcional)...
call :cava_%METHOD%
if errorlevel 1 echo   Aviso: nao foi possivel instalar o cava, continuando.
:project

rem ---------- projeto ----------
set "PROJECT="
for %%n in (ArtexExplorer ArtexExplorerCli) do if not defined PROJECT if exist "%USERPROFILE%\%%n\Cargo.toml" set "PROJECT=%USERPROFILE%\%%n"
if defined PROJECT goto :update
set "PROJECT=%USERPROFILE%\ArtexExplorer"
echo   [ .. ] Clonando em %PROJECT%...
git clone "%REPO_URL%" "%PROJECT%" >>"%LOG%" 2>&1
if errorlevel 1 goto :fail_clone
goto :build

:update
echo   [ .. ] Atualizando %PROJECT%...
git -C "%PROJECT%" pull --ff-only >>"%LOG%" 2>&1
if errorlevel 1 echo   Aviso: git pull falhou, usando a copia local.

:build
pushd "%PROJECT%"
echo.
echo   Compilando e instalando em %ROOT%\bin ...
echo.
rem um .exe em uso nao pode ser sobrescrito, mas pode ser renomeado
set "EXE=%ROOT%\bin\ArtexExplorer.exe"
del /f /q "%EXE%.old" >nul 2>&1
if exist "%EXE%" move /y "%EXE%" "%EXE%.old" >nul
cargo install --path . --root "%ROOT%" --force
if errorlevel 1 goto :fail_build
popd

if not exist "%EXE%" goto :fail_bin
rem remove o binario com o nome antigo
del /f /q "%ROOT%\bin\ArtexExplorerCLI.exe" >nul 2>&1

powershell -NoProfile -Command "$d='%ROOT%\bin'; $p=[Environment]::GetEnvironmentVariable('Path','User'); $l=@(\"$p\".Split(';') | Where-Object {$_}); if ($l -notcontains $d) { [Environment]::SetEnvironmentVariable('Path', (($l + $d) -join ';'), 'User') }" >>"%LOG%" 2>&1

if not defined AUTO goto :finish_menu
echo.
echo   Installation successful!
exit /b 0

:finish_menu
call :header
echo   Installation successful!
echo.
echo   1) Open ArtexExplorer
echo   2) Close Installer
echo.
choice /c 12 /n /m "  Escolha: "
if errorlevel 2 exit /b 0
cd /d "%USERPROFILE%"
"%EXE%"
exit /b 0

rem ================= funcoes =================
:header
if not defined AUTO cls
echo +------------------------------------------+
echo ^|         ArtexExplorer  Installer         ^|
echo +------------------------------------------+
echo.
exit /b 0

:refresh_path
if exist "%CARGO_BIN%" set "PATH=%CARGO_BIN%;%PATH%"
if exist "%ProgramFiles%\Git\cmd" set "PATH=%ProgramFiles%\Git\cmd;%PATH%"
for /d %%d in ("%ProgramFiles%\Rust stable MSVC*") do call set "PATH=%%d\bin;%%PATH%%"
exit /b 0

:git_winget
winget install --id Git.Git -e --accept-package-agreements --accept-source-agreements >>"%LOG%" 2>&1
exit /b 0

:rust_winget
set "ID=Rustlang.Rust.MSVC"
if "%RUST%"=="rustup" set "ID=Rustlang.Rustup"
winget install --id %ID% -e --accept-package-agreements --accept-source-agreements >>"%LOG%" 2>&1
exit /b 0

:git_curl
set "PATTERN=-64-bit.exe"
if /i "%PROCESSOR_ARCHITECTURE%"=="ARM64" set "PATTERN=-arm64.exe"
set "JSON=%TEMP%\git-release.json"
curl.exe -fsSL -o "%JSON%" https://api.github.com/repos/git-for-windows/git/releases/latest >>"%LOG%" 2>&1
if errorlevel 1 exit /b 1
set "GIT_URL="
for /f "usebackq delims=" %%u in (`powershell -NoProfile -Command "(Get-Content -Raw '%JSON%' | ConvertFrom-Json).assets | Where-Object { $_.name -like 'Git-*%PATTERN%' } | Select-Object -First 1 -ExpandProperty browser_download_url"`) do set "GIT_URL=%%u"
if not defined GIT_URL exit /b 1
curl.exe -fL --progress-bar -o "%TEMP%\git-setup.exe" "%GIT_URL%"
if errorlevel 1 exit /b 1
"%TEMP%\git-setup.exe" /VERYSILENT /NORESTART
exit /b 0

:rust_curl
rem sem winget, os dois vem pelo rustup-init; "cargo" usa o perfil minimo
set "ARCH=x86_64"
if /i "%PROCESSOR_ARCHITECTURE%"=="ARM64" set "ARCH=aarch64"
curl.exe -fL --progress-bar -o "%TEMP%\rustup-init.exe" https://win.rustup.rs/%ARCH%
if errorlevel 1 exit /b 1
set "PROFILE=default"
if "%RUST%"=="cargo" set "PROFILE=minimal"
"%TEMP%\rustup-init.exe" -y --profile %PROFILE% >>"%LOG%" 2>&1
exit /b 0

:build_tools
rem o Rust no Windows precisa do linker do Visual Studio Build Tools
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
set "COMPONENT=Microsoft.VisualStudio.Component.VC.Tools.x86.x64"
if /i "%PROCESSOR_ARCHITECTURE%"=="ARM64" set "COMPONENT=Microsoft.VisualStudio.Component.VC.Tools.ARM64"
set "HAS_VC="
if exist "%VSWHERE%" for /f "usebackq delims=" %%i in (`"%VSWHERE%" -products * -requires %COMPONENT% -property installationPath`) do set "HAS_VC=1"
if defined HAS_VC exit /b 0
echo   [ .. ] Instalando Visual Studio Build Tools, pode demorar...
set "VS_ARGS=--passive --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
if /i "%PROCESSOR_ARCHITECTURE%"=="ARM64" set "VS_ARGS=%VS_ARGS% --add %COMPONENT%"
if "%METHOD%"=="curl" goto :vs_curl
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --accept-package-agreements --accept-source-agreements --override "%VS_ARGS%" >>"%LOG%" 2>&1
exit /b 0
:vs_curl
curl.exe -fL --progress-bar -o "%TEMP%\vs_BuildTools.exe" https://aka.ms/vs/17/release/vs_BuildTools.exe
if errorlevel 1 exit /b 1
"%TEMP%\vs_BuildTools.exe" %VS_ARGS%
exit /b 0

rem um cava ja instalado faz o winget retornar erro, por isso o "list"
:cava_winget
winget list --id karlstav.cava -e >nul 2>&1
if not errorlevel 1 exit /b 0
winget install --id karlstav.cava -e --accept-package-agreements --accept-source-agreements >>"%LOG%" 2>&1
exit /b %errorlevel%

:cava_curl
curl.exe -fL --progress-bar -o "%TEMP%\cava.msi" https://github.com/karlstav/cava/releases/latest/download/cava_win_x64_install.msi
if errorlevel 1 exit /b 1
msiexec /i "%TEMP%\cava.msi" /passive /norestart
exit /b %errorlevel%

rem ================= erros =================
:no_tools
echo Aviso: nem winget nem curl.exe foram encontrados.
echo Instale o "App Installer" pela Microsoft Store e rode de novo.
goto :end_error
:fail_git
echo   [ERRO] Nao foi possivel instalar o git.
goto :end_error
:fail_rust
echo   [ERRO] Nao foi possivel instalar o %RUST%.
goto :end_error
:fail_clone
echo   [ERRO] Falha no git clone.
goto :end_error
:fail_build
popd
if exist "%EXE%.old" if not exist "%EXE%" move /y "%EXE%.old" "%EXE%" >nul
echo   [ERRO] Falha no cargo install.
goto :end_error
:fail_bin
echo   [ERRO] Binario nao encontrado em %ROOT%\bin
:end_error
echo   Log: %LOG%
if not defined AUTO pause
exit /b 1