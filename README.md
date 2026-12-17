# ArtexExplorer

Explorador de arquivos no terminal escrito em Rust (`ArtexExplorerCLI`).

# Pré-requisitos

- [Rust e Cargo](https://rustup.rs/) instalados
- Energia :p (opicional)

# Pre Instalacao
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
sudo apt update rustup base-devel rust
```

# Instalação
## Windows

Usando o script automático (`cmd` ou duplo clique):

```bat
install.bat
```

O `install.bat` compila o projeto em modo release, cria o link `ArtexExplorer.exe` em `%LOCALAPPDATA%\ArtexExplorer\bin` (usando `mklink` — equivalente ao `ln -s` — com fallback para hardlink `mklink /H` ou cópia caso não haja permissão de administrador) e adiciona a pasta ao `PATH` do usuário.

Ou manualmente (no Prompt de Comando, como Administrador para `mklink`, ou sem Administrador usando `mklink /H`):

```bat
cargo build --release
mkdir "%LOCALAPPDATA%\ArtexExplorer\bin"
mklink "%LOCALAPPDATA%\ArtexExplorer\bin\ArtexExplorer.exe" "%CD%\target\release\ArtexExplorerCLI.exe"
```

Após instalar, abra um novo terminal e execute `ArtexExplorer`.
## Linux
Usando o script automático:

```sh
chmod +x install.sh
./install.sh
```

Ou manualmente:

```sh
cargo build --release
sudo ln -sf "$(pwd)/target/release/ArtexExplorerCLI" /usr/local/bin/ArtexExplorer
```

Depois disso, você pode executar `ArtexExplorer` de qualquer pasta.

## Uso

```sh
ArtexExplorer
# ou informando uma pasta inicial:
ArtexExplorer /caminho/da/pasta
```

## Configuração (`Config.ini`)

## Localizacao

### - **Linux:** `~/.config/artexconfigexplorer/Config.ini`
### - **Windows:** `%LOCALAPPDATA%\artexconfigexplorer\Config.ini`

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

### Top / Bottom Bar / Dsik

| Key | Type | Default |
| --- | --- | --- |
| **Lefh** | `string` | "{path}" |
| **Center** | `string` | `# (comment)` |
| **Right** | `string` | "{min}/{total}" |
| --- | --- | --- |
| **Disk** | `string` | "{path} {label} {free}/{total}" |

`Na barra de baixo ela esta toda commentada por pradao`
### Normal / Selected

| Key | Default | mode |
| --- | --- | --- |
| **Backgroud** | `#000000` | Normal |
| **TextColor** | `#ffffff` | Normal |
| **Backgroud** | `#ffffff` | Selecetd |
| **TextColor** | `#000000` | Selecetd |

## Format Flags

| Flag | Categoria | Descricao |
| --- | --- | --- |
| **selected** | `Pasta` | o `i (index)` do arquivo |
| **total** | `Pasta` | o total de arquivos da pasta |
| **Dname** | `Pasta` | o nome da pasta |
| **Intens** | `Pasta` | quantidade de subpastas e arquivos |
| **Fname** | `File` | o nome do arquivo |
| **date** | `File` | a data de um arquivo |
| **size** | `Misc` | tamanho da pasta ou arquivo |
| **type** | `Misc` | se o arquivo esta visivel ou nao |
| **path** | `Misc` | caminho da pasta |
| **username** | `Misc` | o nome do seu usurario |
| **version** | `Misc` | versao do Artex Explorer |
| **free** | `Disk` | espaco disponivel |
| **total** | `Disk` | total de armazenamento |
| **path** | `Disk` | o caminho da particao |
| **label** | `Disk` | o nome da Particao