# ArtexExplorer

## A terminal-based file explorer written in Rust (`ArtexExplorerCLI`)

# Keys

| Key | action |
| --- | --- |
| **W/UP** | Go up |
| **S/down** | Go down |
| **C** | Copies a file |
| **X** | Cut a file |
| **D** | Delete a file |
| **V** | Paste the multiple files or a file |
| **Shift + C** | Copy multiple files |
| **Shift + X** | Cut multiple files |
| **Shift + D** | Delete multiple files |
| **O/Enter** | Open a file |
| **N** | Create a file or a folder |
| **H** | Show or hide hidden files |
| **P** | To shorten the path |
| **Z** | pack or unpack a file or folder |
| **L** | Opens the language menu |
| **G** | go to a folder | `(cd)` |
| **Shift + G** | Open the partition menu |

# Themes
## **Default**
<img src=src/assents/Default.PNG></img>
## **Moon**
<img src=src/assents/Moon.PNG></img>
```ini
[General]
Corner = #
selected = ●
BarFill = ●
BarEmpty = ○
[TopBar]
Left = "● {path} | {username}"
Right = "{selected}/{total} ○" 
[Normal]
TextColor = #2ed5ff
[Selected]
Background = #2ed5ff
```
## **DragonFruit**
<img src=src/assents/DragonFruit.PNG></img>
```ini
[General]
Maxfloat = 1
Mode = Linux
Corner = @
selected = >
ClosePath = 1
[TopBar]
Left = "{username} {path}"
Center = "{dd}/{mm} | {hh}:{mn}:{ss}"
Right = "{selected} | {total}"
[BottomBar]
Right = "{version}"
[Normal]
Background = #ff00bf
TextColor = #771259
[Selected]
Background = #771259
TextColor = #ff00bf
```
## **My Config**
<img src=src/assents/@Dimitrof04Config.PNG></img>
```ini
[General]
Maxfloat = 1
Mode = Linux
selected = >
BarFill = ●
BarWidth = 5
[TopBar]
Left = "{username} {path}"
Center = "{dd}/{mm} | {hh}:{mn}:{ss}"
Right = "DPS : {dps} | {selected} | {total}"
[BottomBar]
Right = "{version}"
[Normal]
Background = #000000
TextColor = #80215b
[Selected]
Background = #000000
TextColor = #ff009d
```

## Configs
### General

| Key | Type | Default |
| --- | --- | --- |
| **Maxfloat** | `int` | 2 |
| **DefaultOpen** | `int` | 0 |
| **Mode** | `string` | sys |
| **Corner** | `char` | + |
| **selected** | `char` | * |
| **ShowKeys** | `int` | 1 |
| **Language** | `string` | enus |
| **DPS** | `int` | 30 |
| **ClosePath** | `int` | 0 | 
| **BarFill** | `char` | █ |
| **BarEmpty** | `char` | ░ |

### Top / Bottom Bar / Disk

| Key | Type | Default |
| --- | --- | --- |
| **Left** | `string` | "{path}" |
| **Center** | `string` | "# (comment)" |
| **Right** | `string` | "{min}/{total}" |
| --- | --- | --- |
| **Disk** | `string` | "{path} {label} {free}/{total}" |

*The bottom bar is entirely commented out by default.*
### Normal / Selected

| Key | Default | Mode |
| --- | --- | --- |
| **Background** | `#000000 (Black)` | Normal |
| **TextColor** | `#ffffff (White)` | Normal |
| **Background** | `#ffffff (White)` | Selected |
| **TextColor** | `#000000 (Black)` | Selected |

## Format Flags

| Flag | Category | Description |
| --- | --- | --- |
| --- | **Folder** | Folder Flags |
| **selected** | `Folder` | The `i (index)` of the file |
| **total** | `Folder` | The total number of files in the folder |
| **Dname** | `Folder` | The name of the Directory |
| **Intens** | `Folder` | The number of subfolders and files |
| **Fname** | `File` | The name of the file |
| **date** | `File` | The date of a file |
| --- | **Misc** | Misc Flags |
| **%%** | `Misc` | The percentage that the file/subfolder occupies in the folder |
| **bar** | `Misc` | The bar shows, through its size, how much space that file/subfolder occupies |
| **size** | `Misc` | The size of the folder or file |
| **type** | `Misc` | Is a folder or a File |
| **path** | `Misc` | The path to the folder |
| **username** | `Misc` | Your username |
| **version** | `Misc` | The version of Artex Explorer |
| **ShowDPS** | `Misc` | Shows how many drawings per second are being generated |
| --- | **Time** | Time Flags |
| **hh** | `Time` | The current hour |
| **mn** | `Time` | The current minutes |
| **ss** | `Time` | The current seconds |
| **dd** | `Time` | The current day |
| **mm** | `Time` | The current month |
| **yy** | `Time` | The current year |
| --- | **Disk** | Disk Flags `Use only in the partition menu` |
| **free** | `Disk` | Available space |
| **total** | `Disk` | Total storage capacity |
| **path** | `Disk` | The path to the partition |
| **label** | `Disk` | The name of the partition |

## Location files
### Config File
#### - **Linux:** `~/.config/ArtexExplorer/Config.ini`
#### - **Windows:** `%LOCALAPPDATA%\ArtexExplorer\Config.ini`
### Fan Languages
#### **Linux:** `~/.config/ArtexExplorer/Fan_Languages/`
#### - **Windows:** `%LOCALAPPDATA%\ArtexExplorer\Fan_Languages\`

# Prerequisites

- [Rust and Cargo](https://rustup.rs/) installed
- Energy :p (optional)

# Pre Installation
## [Windows Rust Install](https://rust-lang.org/pt-BR/learn/get-started/)
## Linux
### Base Arch
```sh
# Update System
Sudo pacman -Syu

# install rust and cargo
sudo pacman -S --needed rustup base-devel rust git --noconfirm
```
### Base Debian ou Ubuntu
```sh
# Update System
sudo apt update
sudo apt upgrade

# Install rust and cargo
sudo apt install build-essential rustup git
rustup-init
```

## Base Fedora / RHEL
```sh
# Update System
sudo dnf upgrade --refresh

# Install rust and cargo
sudo dnf install rust cargo rustup git
rustup-init
```

## Base Gentoo
```sh
# Update System
sudo emaint sync -a
sudo emerge --sync
sudo emerge -uDN @world

sudo emerge --ask --verbose dev-vcs/git

# Install rust and cargo
sudo emerge --ask dev-lang/rust
# Pre compilado
sudo emerge --ask dev-lang/rust-bin
```

# Installation

# First Step

Clone the repository and enter it
```
git clone https://github.com/Dimitrof04/ArtexExplorerCli
cd ArtexExplorerCli
```

## Windows

Using the automated script (`cmd` or double-click),
!it is located inside the repository you cloned

```bat
install.bat
```

The `install.bat` script compiles the project in release mode, creates a link to `ArtexExplorer.exe` in `%LOCALAPPDATA%\ArtexExplorer\bin` (using `mklink` — equivalent to `ln -s` — with a fallback to a hard link `mklink /H` or a file copy if administrator privileges are unavailable), and adds the folder to the user's `PATH`.

Alternatively, perform it manually (in Command Prompt—run as Administrator for `mklink`, or without Administrator privileges by using `mklink /H`):

```bat
cargo build --release
mkdir "%LOCALAPPDATA%\ArtexExplorer\bin"
mklink "%LOCALAPPDATA%\ArtexExplorer\bin\ArtexExplorer.exe" "%CD%\target\release\ArtexExplorerCLI.exe"
```

After installation, open a new terminal and run `ArtexExplorer`. ## Linux
Using the automatic script:

```sh
chmod +x install.sh
./install.sh
```

Or manually:

```sh
cargo build --release
sudo ln -sf "$(pwd)/target/release/ArtexExplorerCLI" /usr/local/bin/ArtexExplorer
```

After this, you can run `ArtexExplorer` from any directory.

## Usage

```sh
ArtexExplorer
# or by specifying an initial directory:
ArtexExplorer /path/to/directory
```

# Alerts

## `This is the alpha version; expect glitches and bugs`
## **ArtexExplorer** does not yet recognize **100%** of the `flags, configs, and keys`
## Sorry Mac users :( | I will try to bring support for Mac soon.

# License

## This project is licensed under the **GNU General Public License v3.0 (GPL-3.0)** - see the [LICENSE](LICENSE) file for details.
