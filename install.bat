@echo off
rem ArtexExplorer installer (Windows 10/11)
rem   installnew.bat               interactive menu
rem   installnew.bat --AutoUpd     git pull + rebuild, no questions, installs no packages
rem   installnew.bat --AutoInstall default install, no questions (used by the in-app updater)

rem git pull may change this file while it runs, so run from a temporary copy
set "SELF=%~n0"
if "%SELF:~0,9%"=="artex-run" goto :start
set "COPYBAT=%TEMP%\artex-run-%RANDOM%.bat"
copy /y "%~f0" "%COPYBAT%" >nul || goto :start
"%COPYBAT%" %*

:start
setlocal EnableExtensions DisableDelayedExpansion
set "REPO_URL=https://github.com/Dimitrof04/ArtexExplorerCli.git"
set "LOG=%TEMP%\artex-install-%RANDOM%.log"
set "MODE=menu" & set "RUST=cargo" & set "UPDATE_SYSTEM=1" & set "WARNED=0"
set "O_cava=1" & set "O_vim=1" & set "O_neovim=1" & set "O_code=1" & set "O_python=1"
set "ORIGPATH=%PATH%"
type nul >"%LOG%"

:args
if "%~1"=="" goto :args_done
if /i "%~1"=="--AutoUpd" (set "MODE=update") else if /i "%~1"=="--AutoInstall" (set "MODE=auto") else goto :bad_arg
shift
goto :args
:bad_arg
set "ERR=Unknown option: %~1"
goto :die

:args_done
call :refresh_path
if "%MODE%"=="update" goto :mode_update
if "%MODE%"=="auto" goto :mode_auto

rem ---------- menu ----------
:main_menu
cls
call :title
echo   1. Install
echo   2. Exit
echo.
choice /c 12 /n /m "  Choose: "
if errorlevel 2 exit /b 0

:select_screen
cls
call :title
set "C=[ ]" & set "R=[ ]"
if "%RUST%"=="cargo" (set "C=[X]") else set "R=[X]"
echo       [X] git (required)
echo   1.  %C% cargo  (cargo or rustup)
echo   2.  %R% rustup (one of these two)
call :item 3 cava "%O_cava%"
call :item 4 vim "%O_vim%"
call :item 5 neovim "%O_neovim%"
call :item 6 code "%O_code%"
call :item 7 python "%O_python%"
call :item U "Update System" "%UPDATE_SYSTEM%"
echo   I.  Install ArtexExplorer
echo   B.  Back
echo.
choice /c 1234567UIB /n /m "  Choose: "
set "K=%errorlevel%"
if "%K%"=="1" set "RUST=cargo"
if "%K%"=="2" set "RUST=rustup"
if "%K%"=="3" set /a O_cava=1-O_cava
if "%K%"=="4" set /a O_vim=1-O_vim
if "%K%"=="5" set /a O_neovim=1-O_neovim
if "%K%"=="6" set /a O_code=1-O_code
if "%K%"=="7" set /a O_python=1-O_python
if "%K%"=="8" set /a UPDATE_SYSTEM=1-UPDATE_SYSTEM
if "%K%"=="9" goto :do_install
if "%K%"=="10" goto :main_menu
goto :select_screen

rem ---------- modes ----------
:mode_update
set "GIT_TERMINAL_PROMPT=0"
set "ERR=git not found. Run the installer without --AutoUpd first."
where git >nul 2>&1 || goto :die
set "ERR=cargo not found. Run the installer without --AutoUpd first."
where cargo >nul 2>&1 || goto :die
call :get_project || goto :die
call :build_and_install || goto :die
echo.
echo   ArtexExplorer updated: %BIN%
exit /b 0

:mode_auto
set "UPDATE_SYSTEM=0"
:do_install
echo.
call :requirements || goto :die
call :get_project || goto :die
call :build_and_install || goto :die
echo.
echo   Installation successful!
if "%MODE%"=="auto" exit /b 0
if "%WARNED%"=="1" echo   There were warnings, see the messages above. Log: %LOG%
echo.
choice /c OE /n /m "  [O] Open ArtexExplorer   [E] Exit: "
if errorlevel 2 exit /b 0
cd /d "%USERPROFILE%"
"%BIN%"
exit /b 0

:die
echo.
echo   [ERROR] %ERR%
echo   Log: %LOG%
if "%MODE%"=="menu" pause
exit /b 1

rem ---------- screen ----------
:title
echo.
echo   ===  A r t e x   E x p l o r e r  ===
echo.
exit /b 0

:item
set "M=[ ]"
if "%~3"=="1" set "M=[X]"
echo   %~1.  %M% %~2 (optional)
exit /b 0

:warn
echo   [WARN] %~1
set "WARNED=1"
exit /b 0

rem ---------- system ----------
:refresh_path
for /f "usebackq delims=" %%P in (`powershell -NoProfile -Command "[Environment]::GetEnvironmentVariable('Path','Machine')+';'+[Environment]::GetEnvironmentVariable('Path','User')"`) do set "PATH=%%P;%USERPROFILE%\.cargo\bin;%ORIGPATH%"
exit /b 0

rem winget_install ID NAME
:winget_install
where winget >nul 2>&1 || exit /b 1
winget list --id %~1 -e --accept-source-agreements >nul 2>&1 && (
    echo   [ OK ] %~2 already installed
    exit /b 0
)
echo   [ .. ] Installing %~2
winget install --id %~1 -e --accept-package-agreements --accept-source-agreements
if errorlevel 1 (
    echo   [FAIL] %~2
    exit /b 1
)
echo   [ OK ] %~2
call :refresh_path
exit /b 0

:requirements
if not "%UPDATE_SYSTEM%"=="1" goto :req_git
echo   [ .. ] Updating system (may take a while)
winget upgrade --all --accept-package-agreements --accept-source-agreements
if errorlevel 1 call :warn "System update failed or was incomplete."

:req_git
where git >nul 2>&1 || call :winget_install Git.Git git
set "ERR=git is required and could not be installed. Is winget (App Installer) available?"
where git >nul 2>&1 || exit /b 1

if "%RUST%"=="rustup" goto :req_rustup
where cargo >nul 2>&1 && goto :req_cc
call :winget_install Rustlang.Rust.MSVC cargo && goto :req_cargo_check
call :warn "Could not install cargo, trying rustup."

:req_rustup
where rustup >nul 2>&1 || call :winget_install Rustlang.Rustup rustup
call :refresh_path
where rustup >nul 2>&1 && rustup default stable-msvc
if errorlevel 1 call :warn "rustup setup failed, trying the cargo already on the system."

:req_cargo_check
call :refresh_path
set "ERR=cargo is not available. Open a new terminal and try again."
where cargo >nul 2>&1 || exit /b 1

:req_cc
rem Rust on Windows needs the Visual Studio C++ Build Tools
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
set "VSPATH="
if exist "%VSWHERE%" for /f "usebackq delims=" %%V in (`"%VSWHERE%" -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VSPATH=%%V"
if defined VSPATH goto :req_optional
echo   [ .. ] Installing C++ Build Tools (large download)
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --force --accept-package-agreements --accept-source-agreements --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
set "ERR=Install the Visual Studio C++ Build Tools (Desktop development with C++), then run again."
if errorlevel 1 exit /b 1

:req_optional
if "%O_cava%"=="1" call :winget_install karlstav.cava cava || call :warn "cava was not installed."
if "%O_vim%"=="1" call :winget_install vim.vim vim || call :warn "vim was not installed."
if "%O_neovim%"=="1" call :winget_install Neovim.Neovim neovim || call :warn "neovim was not installed."
if "%O_code%"=="1" call :winget_install Microsoft.VisualStudioCode code || call :warn "code was not installed."
if "%O_python%"=="1" call :winget_install Python.Python.3.13 python || call :warn "python was not installed."
exit /b 0

rem ---------- project ----------
:get_project
for %%N in (ArtexExplorer ArtexExplorerCli) do if exist "%USERPROFILE%\%%N\Cargo.toml" (
    set "PROJECT=%USERPROFILE%\%%N"
    goto :pull
)
set "PROJECT=%USERPROFILE%\ArtexExplorer"
echo   [ .. ] Cloning into %PROJECT%
set "ERR=git clone failed."
git clone "%REPO_URL%" "%PROJECT%" || exit /b 1
exit /b 0
:pull
echo   [ .. ] Updating %PROJECT% (git pull)
git -C "%PROJECT%" pull --ff-only || call :warn "git pull failed, building the local copy."
exit /b 0

:build_and_install
set "DEST="
for /f "delims=" %%B in ('where ArtexExplorer.exe 2^>nul') do if not defined DEST set "DEST=%%B"
if not defined DEST set "DEST=%LOCALAPPDATA%\Programs\ArtexExplorer\ArtexExplorer.exe"
set "OUT=%TEMP%\artex-build-%RANDOM%"

echo.
echo   Building ArtexExplorer...
echo.
cargo install --path "%PROJECT%" --root "%OUT%" --locked --force
set "ERR=Build failed. Check the messages above. Cargo may be too old (1.85+ needed): try rustup."
if errorlevel 1 goto :build_fail

for %%D in ("%DEST%") do set "DESTDIR=%%~dpD"
set "DESTDIR=%DESTDIR:~0,-1%"
if not exist "%DESTDIR%" mkdir "%DESTDIR%"

rem a running .exe cannot be overwritten, but it can be renamed
del /q "%DEST%.old" >nul 2>&1
if exist "%DEST%" move /y "%DEST%" "%DEST%.old" >nul 2>&1
copy /y "%OUT%\bin\ArtexExplorer.exe" "%DEST%" >nul
set "ERR=Could not copy the binary to %DEST%"
if errorlevel 1 goto :copy_fail
del /q "%DEST%.old" >nul 2>&1
rmdir /s /q "%OUT%"
set "BIN=%DEST%"

rem add the folder to the user PATH
powershell -NoProfile -Command "$d=$env:DESTDIR; $p=''+[Environment]::GetEnvironmentVariable('Path','User'); $m=''+[Environment]::GetEnvironmentVariable('Path','Machine'); if((($p+';'+$m) -split ';') -notcontains $d){[Environment]::SetEnvironmentVariable('Path', ($p.TrimEnd(';')+';'+$d).TrimStart(';'), 'User')}"
if errorlevel 1 call :warn "Could not add ArtexExplorer to PATH."
exit /b 0

:copy_fail
if exist "%DEST%.old" move /y "%DEST%.old" "%DEST%" >nul 2>&1
:build_fail
rmdir /s /q "%OUT%" >nul 2>&1
exit /b 1