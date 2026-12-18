# ArtexExplorer

## A terminal-based file explorer written in Rust (`ArtexExplorerCLI`).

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
| **G** | ir pra uma pasta `(cd)` |
| **Shift + G** | Open the partition menu |

# Themes
## **Default**
<img src=src/assents/Default.PNG></img>
## **Moon**
<img src=src/assents/Moon.PNG></img>
```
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
## **My Config**
<img src=src/assents/@Dimitrof04.PNG></img>
```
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
| **AutoRefresh** | `int` | 500 |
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
| --- | **Folder** | --- |
| **selected** | `Folder` | The `i (index)` of the file |
| **total** | `Folder` | The total number of files in the folder |
| **Dname** | `Folder` | The name of the Directory |
| **Intens** | `Folder` | The number of subfolders and files |
| **Fname** | `File` | The name of the file |
| **date** | `File` | The date of a file |
| --- | **Misc** | --- |
| **%%** | `Misc` | The percentage that the file/subfolder occupies in the folder |
| **bar** | `Misc` | The bar shows, through its size, how much space that file/subfolder occupies |
| **size** | `Misc` | The size of the folder or file |
| **type** | `Misc` | Is a folder or a File |
| **path** | `Misc` | The path to the folder |
| **hh** | `Misc` | The current hour |
| **mn** | `Misc` | The current minutes |
| **ss** | `Misc` | The current seconds |
| **dd** | `Misc` | The current day |
| **mm** | `Misc` | The current month |
| **yy** | `Misc` | The current year |
| **username** | `Misc` | Your username |
| **version** | `Misc` | The version of Artex Explorer |
| --- | **Disk** | --- |
| **free** | `Disk` | Available space |
| **total** | `Disk` | Total storage capacity |
| **path** | `Disk` | The path to the partition |
| **label** | `Disk` | The name of the partition |

# Prerequisites

- [Rust and Cargo](https://rustup.rs/) installed
- Energy :p (optional)

# Pre Installation
## [Windows Rust Install](https://rust-lang.org/pt-BR/learn/get-started/)
## Linux
### Base Arch
```
# Update System
Sudo pacman -Syu

# install rust and cargo
sudo pacman -S --needed rustup base-devel rust --noconfirm
```

### Base Debian ou Ubuntu
```
# Update System
Sudo apt update

# install rust and cargo
sudo apt install rustup base-devel rust
```

# Installation
## Windows

Using the automatic script (`cmd` or double-click):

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

## Configuration (`Config.ini`)

## Location

### - **Linux:** `~/.config/ArtexExplorer/Config.ini`
### - **Windows:** `%LOCALAPPDATA%\ArtexExplorer\Config.ini`

# Alerts

## `This is the alpha version; expect glitches and bugs`
## **ArtexExplorer** does not yet recognize **100%** of the `flags, configs, and keys`

# License

## This project is licensed under the **GNU General Public License v3.0 (GPL-3.0)** - see the [LICENSE](LICENSE) file for details.