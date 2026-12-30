# ArtexExplorer

## It is a file explorer—much like others—that is highly customizable, compatible, and runs in a terminal

**Compatible and Stable**
**Highly customizable via the `Config.ini` file**
**Run in the `terminal`**
**Accepts fan-made languages**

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
## **Christmas 2026**
<img src=src/assents/Christmas-2026.png></img>
```ini
[General]
Corner = +
BarFill = ●
BarEmpty = ○
BarWidth = 7
[TopBar]
Left = "> {path}"
Right = "○ {selected}/{total} ○" 
Center = "~ Merry Christmas {username} ~"
[Normal]
TextColor = #8bff59
[Selected]
Background = #ffffff
TextColor = #b80808
[File]
format = format = "{Fname} {$Intens + Presents} {size} {date} {bar}{%%}"
```
## **My Config**
<img src=src/assents/@Dimitrof04Config.PNG></img>
```ini
[General]
BarFill = ●
BarEmpty = ○
BarWidth = 7
multpliselected = $
[TopBar]
Left = "> {path}"
Right = "○ {selected}/{total} ○" 
Center = "{mm}/{dd}/{yy} | {hh}:{mn}:{ss}" # uncomment to enable center
[BottomBar]
Left = "{OS} {PType}"
Center = "{$cava=50}"
Right = "{version}"
[Normal]
TextColor = #e600ff
Background = #ffffff
[Selected]
Background = #000000
TextColor = #ee00ff
[File]
format = "{index} {Fname} {$Intens} {size} {date} {bar}{%%}"
```

# [Download : **ClickHere**](https://github.com/Dimitrof04/ArtexExplorerCli/releases/)
## **! Although it is rare, if a version for your processor is not available on the "release" page, you will need to install the program**

# Installation or Update
> First steps and permanent language: [Getting Started]()

## Windows
```sh
curl.exe -fsSLo "%TEMP%\install.bat" https://raw.githubusercontent.com/Dimitrof04/ArtexExplorerCli/refs/heads/main/install.bat && "%TEMP%\install.bat"
```

## Linux | MacOS | Termux

```sh
curl -fsSL https://raw.githubusercontent.com/Dimitrof04/ArtexExplorerCli/refs/heads/main/install.sh | sh
```

## Usage

```sh
ArtexExplorer
# or by specifying an initial directory:
ArtexExplorer /path/to/directory
```

# [Firts Steps](https://github.com/Dimitrof04/ArtexExplorerCli/wiki/FirstSteps)

# Keysbinds

| Key | action |
| --- | --- |
| **W/UP** | Go up |
| **S/down** | Go down |
| **SPACE** | selected intem |
| **ESCAPE** | Clear selectedlist or Exit **ArtexExplorer** |
| **C** | Copies a file |
| **X** | Cut a file |
| **D** | Delete a file |
| **Shift + C** | Copy multiple files |
| **Shift + X** | Cut multiple files |
| **Shift + D** | Delete multiple files |
| **V** | Paste the multiple files or a file |
| **O/Enter** | Open a file |
| **N** | Create a file or a folder |
| **F** | Find a File or a Folder |
| **H** | Show or hide hidden files |
| **P** | To shorten the path |
| **Z** | pack or unpack a selectes or a selected cursor intem |
| **L** | Opens the language menu |
| **:** | Run command |
| **U** | Update ArtexExplorer |
| **G** | go to a folder | `(cd)` |
| **/** | Execute Comand From **ArtexExplorer** |
| **Shift + G** | Open the partition menu |

## ArtexCommands
| Command | Description |
| --- | --- |
| **Gotodir** | Go to a directory |
| **Runcommand** | Run a command |
| **New** | Create an item |
| **Rename** | Rename an item |
| **Delete** | Delete an item |
| `Reload` | ??? (unknown) |
| **Hidden** | Toggle the visibility of hidden items |
| **Disks** | Show the disks/partitions menu |
| **Lang** | Show the menu of available languages ​​|
| **Update** | Show the installation or update menu |
| **open-releases** | Open the releases page in the browser |
> ArtexCommands are case-insensitive (they accept both `UPPERCASE` and `lowercase` letters)
## Configs
> Full guide on the wiki: [Config.ini]()

### General

| Key | Type | Default |
| --- | --- | --- |
| **Maxfloat** | `int` | 2 |
| **DefaultOpen** | `int` | 0 |
| **Mode** | `string` | sys |
| **Corner** | `char` | + |
| **selected** | `char` | > |
| **multpliselected** | `char` | + |
| **ShowKeys** | `int` | 1 |
| **Language** | `string` | enus |
| **DPS** | `int` | 30 |
| **ClosePath** | `int` | 0 | 
| **BarFill** | `char` | █ |
| **BarEmpty** | `char` | ░ |
| **TerminalTransparancy** | `int` | 1 |

### Top / Bottom Bar / Disk

| Key | Type | Default |
| --- | --- | --- |
| **TopBar** | --- | --- |
| **Left** | `string` | "{path}" |
| **Center** | `string` | ``# (comment)`` |
| **Right** | `string` | "{min}/{total}" |
| **BottomBar** | --- | --- |
| **Left** | `string` | ``# (comment)`` |
| **Center** | `string` | ``# (comment)`` |
| **Right** | `string` | "{version}" |
| --- | --- | --- |
| **File** | `string` | "{Fname} {type} {size} {date} {Intens} {bar}{%%}" |
| **Disk** | `string` | "{path} {label} {free}/{total}" |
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
| --- | **Intens** | Intens `(Folder && File)` Flags |
| **selected** | `Intens` | The `i (index)` of the file |
| **total** | `Intens` | The total number of files in the folder |
| **Dname** | `Intens` | The name of the Directory |
| **Fname** | `Intens` | The name of the file |
| **date** | `Intens` | The date of a file |
| **index** | `Intens` | The index the file (s)
| **%%** | `Intens` | The percentage that the file/subfolder occupies in the folder |
| **bar** | `Intens` | The bar shows, through its size, how much space that file/subfolder occupies |
| **size** | `Intens` | The size of the folder or file |
| **type** | `Intens` | Is a folder or a File |
| **path** | `Intens` | The path to the folder |
| --- | **Misc** | Misc Flags |
| **username** | `Misc` | Your **username** |
| **version** | `Misc` | The **version** of Artex Explorer |
| **dps** | `Misc` | Shows how many `dps (drawings per second)` are being generated |
| --- | **Time** | Time Flags |
| **hh** | `Time` | The current **hour** |
| **mn** | `Time` | The current **minutes** |
| **ss** | `Time` | The current **seconds** |
| **dd** | `Time` | The current **day** |
| **mm** | `Time` | The current **month** |
| **yy** | `Time` | The current **year** |
| --- | **System** | System Flags |
| **OS** | `System` | Your **OS (Operating System)** |
| **Cpu** | `System` | Displays the amount of CPU currently in use. |
| **CpuMax** | `System` | Displays the maximum available CPU limit. |
| **Ram** | `System` | Displays the amount of RAM currently in use (e.g., `5.3g`). |
| **RamMax** | `System` | Displays the maximum available RAM limit (e.g., `16gb`). |
| **Ssd** | `System` | Displays the amount of SSD space currently in use. |
| **SsdMx** | `System` | Displays the maximum available SSD space limit. |
| **Thr** | `System` | Displays the number of threads in the system. |
| **PType** | `System` | Your **processor type**. |
| **Ps** | `System` | Displays the number of running processes. |
| **Cores** | `System` | Displays the number of processor cores. |
| --- | **Disk** | Disk Flags `Use only in the partition menu` |
| **free** | `Disk` | Available space |
| **total** | `Disk` | Total storage capacity |
| **path** | `Disk` | The path to the `partition` |
| **label** | `Disk` | The name of the `partition` |

## Complaxe Flags
| Flag | Category | Default / Example | Value |
| --- | --- | --- | ---|
| **Cava** | `Misc` | "{$cava=8}" | `int` |
| **Intens** | `Intens` | {$Intens + Intens} | `string` |

## Tags Flags
| Flag | Description |
| --- | --- |
| **\<L\>** | Move the text to the left `(this doesn't work, as the text already starts on the left)` |
| **\<C\>** | Center the rest of the text |
| **\<R\>** | Move the text to the right |
| **\<n\>** | Aplica formatação de texto normal. |
| **\<S\>** | Aplica formatação em **negrito**. |
| **\<~\>** | Aplica formatação <u>sublinhada</u>. |
| **\<i\>** | Aplica formatação em *itálico*. |

#### ! It is not possible to use the `<L>`, `<C>`, and `<R>` tags in the Topbar and Bottombar
#### ! ArtexExplorer throws an error after you center the text, following an alignment to either the right or the left.

#### ! For the cava tag to work you need to have [Cava](https://github.com/karlstav/cava) installed
## Location files
### Config File
#### - **Linux/Termux:** `~/.config/ArtexExplorer/Config.ini`
#### - **Windows:** `%LOCALAPPDATA%\ArtexExplorer\Config.ini`
#### - **macOS:** `~/Library/Application Su/ArtexExplorer/Config.ini`
### Fan Languages
> How to create and translate: [Fan Languages](https://github.com/Dimitrof04/ArtexExplorerCli/wiki/Fan_lang)

#### - **Linux/Termux:** `~/.config/ArtexExplorer/Fan_Languages/`
#### - **Windows:** `%LOCALAPPDATA%\ArtexExplorer\Fan_Languages\`
#### - **macOS:** `~/Library/Application Support/ArtexExplorer/Fan_Languages/`

# Alerts

## `This is the alpha version; expect glitches and bugs`
## **ArtexExplorer** does not yet recognize **100%** of the `flags, configs, and keys`
## Sorry Mac users :( | I will try to bring support for Mac soon `In the current version, ArtexExplorer works on MacOS, but some important functions may fail`
## Perhaps ArtexExplorer does not yet support a transparent background for your terminal (though this is a very rare occurrence).

# License

## This project is licensed under the **GNU General Public License v3.0 (GPL-3.0)** - see the [LICENSE](LICENSE) file for details.
