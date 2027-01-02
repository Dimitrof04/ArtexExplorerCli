# ArtexExplorer
<img width="256" height="256" alt="ArtexExplorerLogo" src="https://github.com/user-attachments/assets/f404d240-6666-4a2f-abee-74f61d353c91" />

**Compatible and Stable**

**Highly customizable via the `Config.lua` file**

**Run in the `terminal`**

**Accepts fan-made languages**

# Summary
### [**1** ~ Themes](#themes)
### [**2** ~ Dowload](#download--clickhere)
### [**3** ~ Install](#installation-or-update)
### [**4** ~ Summary](#firts-steps)
### [**5** ~ Keysbinds](#keysbinds)
### [**6** ~ ArtexCommands](#artexcommands)
### [**7** ~ ALL Flags](#to-see-the-formated-flags-please-visit-our-documentation-wiki)
### [**8** ~ Location Files](#location-files)
### [**9** ~ Alerts ](#alerts)
### [**10** ~ Official Languages](#official-languages)
### [**11** ~ License ](#license)

> [!NOTE]
> "Intem" means that the object in question can be a folder, subfolder, or file.

# Themes
## **Default**
<img src=src/assents/Default.PNG></img>
## **Moon**
<img src=src/assents/Moon.PNG></img>
```lua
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
```lua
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
```lua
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
format = format = "{Fname} <R> {$Intens + Presents} {size} {date} {bar}{%%}"
```
## **My Config**
<img src=src/assents/@Dimitrof04Config.PNG></img>
```lua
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
format = "{index} {Fname} <R> {$Intens} {size} {date} {bar}{%%}"
```

# [Download : **ClickHere**](https://github.com/Dimitrof04/ArtexExplorerCli/releases/)
## **! Although it is rare, if a version for your processor is not available on the "release" page, you will need to install the program**

# Installation or Update

1. [**Windows**](#windows)
2. [**Arch Linux**](#archlinux-pkgbuild)
3. [**Nix OS**](#nixos)
4. [**Linux/Termux/MacOs**](#linux--macos--termux)
> First steps and permanent language: [Getting Started](https://github.com/Dimitrof04/ArtexExplorerCli/wiki/FirstSteps)

## Windows
```sh
curl.exe -fsSLo "%TEMP%\install.bat" https://raw.githubusercontent.com/Dimitrof04/ArtexExplorerCli/refs/heads/main/install.bat && "%TEMP%\install.bat"
```

## ArchLinux (PKGBUILD)
```sh
mkdir -p ~/.cache/AECINSTALLCACHE
git clone https://github.com/Dimitrof04/ArtexExplorerCli.git ~/ArtexExplorerCli
mv ~/ArtexExplorerCli/PKGBUILD-release ~/.cache/AECINSTALLCACHE/PKGBUILD
cd ~/.cache/AECINSTALLCACHE
makepkg -si # Install last-release
rm -rf ~/.cache/AECINSTALLCACHE
```
> [!WARNING]
> Unfortunately, the [AUR](https://aur.archlinux.org/) has disabled new user registrations, 
> And since I didn't have an account,
> it is currently not possible to install ArtexExplorer using **Yay** or **Paru**

Unfortunately, the AUR has disabled new user registrations, and since I didn't have an account, 

## NixOS 

#### 1 First Open **/etc/nixos/configuration.nix**
#### Add the following packages within systemPackages
```nix
environment.systemPackages = with pkgs; [
    git # Required for installation
    # Choose rustup or the 2 options below
    rustup
    # cargo
    # rustc

    # More good options to add too
    cava
    vim
    neovim
    vscode
    python3
  ];
```
#### 2 Now run these 3 commands
```sh
sudo nixos-rebuild switch --upgrade
git clone https://github.com/Dimitrof04/ArtexExplorerCli.git ~/ArtexExplorerCli
cd ~/ArtexExplorerCli && ./install.sh --AutoInstall
```

## Linux | MacOS | Termux

```sh
curl -fsSL https://raw.githubusercontent.com/Dimitrof04/ArtexExplorerCli/refs/heads/main/install.sh | bash
```

## To open or run after installation

```sh
ArtexExplorer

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
| **T** | Open the Theme Menu |
| **:** | Run command |
| **U** | Update ArtexExplorer |
| **G** | go to a folder : `(cd)` |
| **/** | Execute Comand From **ArtexExplorer** |
| **Shift + G** | Open the partition menu |
| **Tab/⮕** | AutoCompleted |
| **Ctrl+S** | Save a file in the editor |
| **Ctrl+C** | Exit **ArtexExplorer** immediately |

## ArtexCommands

| Command | Description |
| --- | --- |
| **AskGotoDir** | Open the go-to-directory prompt or navigate directly to the folder |
| **AskRunCommand** | Open the command prompt or execute the command directly |
| **AskNew** | Open the create-item prompt or create the item directly |
| **AskRename** | Open the rename-item prompt |
| **AskDelete** | Open the delete confirmation prompt |
| **AskFind** | Open the search prompt |
| **Find** | Open the search prompt or search by term |
| **GotoDir** | Go to a folder |
| **RunCommand** | Run a command |
| **New** | Create an item |
| **Rename** | Rename an item |
| **Delete** | Delete an item |
| **Reload** | Reload configuration / state |
| **Hidden** | Toggle visibility of hidden items |
| **Theme** | Open the themes menu or apply a theme |
| **Disks** | Show the disks / partitions menu |
| **Lang** | Show the available languages menu |
| **OpenUpdateMenu** | Open the update menu |
| **Update** | Start installation or update |
| **OpenReleases** | Open the releases page in the browser |
> Os ArtexCommands aceita letras `MAIUSCULAS` e `minusculas`
## Configs
> [!Note]
> Full guide on the wiki: [Config.lua](https://github.com/Dimitrof04/ArtexExplorerCli/wiki/Config_lua)

#### [**EASY CONFIG**](https://github.com/Dimitrof04/ArtexExplorerCli-EasyConfig)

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

# To see the Formated Flags, please visit our documentation (Wiki)!!
## [Normal Flags](https://github.com/Dimitrof04/ArtexExplorerCli/wiki/Config_lua#22-normal-flags)
## [Complax Flags](https://github.com/Dimitrof04/ArtexExplorerCli/wiki/Config_lua#23-complex-flags)
## [Tag Flags](https://github.com/Dimitrof04/ArtexExplorerCli/wiki/Config_lua#24-tag-flags)

#### ! For the cava tag to work you need to have [Cava Github](https://github.com/karlstav/cava) installed

# Location files
### Config File
#### - **Linux/Termux:** `~/.config/ArtexExplorer/Config.lua`
#### - **Windows:** `%LOCALAPPDATA%\ArtexExplorer\Config.lua`
#### - **macOS:** `~/Library/Application Su/ArtexExplorer/Config.lua`

### Fan Languages
> How to create and translate: [Fan Languages](https://github.com/Dimitrof04/ArtexExplorerCli/wiki/Fan_lang)

#### - **Linux/Termux:** `~/.config/ArtexExplorer/Fan_Languages/`
#### - **Windows:** `%LOCALAPPDATA%\ArtexExplorer\Fan_Languages\`
#### - **macOS:** `~/Library/Application Support/ArtexExplorer/Fan_Languages/`

> [!IMPORTANT]
> To use a fan-made language, simply place the .json file(s) inside the "Fan_Languages" folder.

# Alerts

## DONT USE PLEASE DO NOT USE **CAPS LOCK** WITHIN **ARTEXEXPLORERCLI**

## `This is the alpha version; expect glitches and bugs`

## **ArtexExplorer** does not yet recognize **100%** of the `flags, configs, and keys`

## Sorry Mac users :( | I will try to bring support for Mac soon `In the current version, ArtexExplorer works on MacOS, but some important functions may fail`

## Perhaps ArtexExplorer does not yet support a transparent background for your terminal (though this is a very rare occurrence).

# Official Languages

| Language | Code |
| --- | --- |
| **Portuguese (Brazil)** | `ptbr` |
| **Portuguese (Portugal)** | `ptpt` |
| **English (United States)** | `enus` |
| **English (United Kingdom)** | `engb` |
| **German (Germany)** | `dede` |
| **Spanish (Spain)** | `eses` |
| **French (France)** | `frfr` |
| **Italian (Italy)** | `itit` |
| **Chinese (Simplified)** | `zhcn` |
| **Japanese** | `jajp` |
| **Korean** | `kokr` |
| **Russian** | `ruru` |
| **Polish (Russian)** | `plpl` |

# License

## This project is licensed under the **GNU General Public License v3.0 (GPL-3.0)** - see the [LICENSE](LICENSE) file for details.
