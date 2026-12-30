//! Desenho da tela.

mod bar;
mod cava;
mod colors;
mod config;
mod datetime;
mod draw;
mod layout;
mod list;
mod menu;
mod output;
mod system;
mod tags;

pub use config::terminal_transparent;
pub use draw::draw;
pub use system::uses_cava;

// mod.rs      -> declara os módulos e reexporta `draw`, `uses_cava` e `terminal_transparent`
// draw.rs     -> a função `draw`
// config.rs   -> `UiTheme`, keys do Config.ini e formato padrão
// colors.rs   -> aplicação das cores
// tags.rs     -> `{$Intens}` e tags das linhas
// system.rs   -> `{OS}`, `{PType}` e tags de sistema
// cava.rs     -> `{$cava=N}`
// bar.rs      -> TopBar e BottomBar, com suas tags
// layout.rs   -> `<L> <C> <R>` e montagem das linhas
// list.rs     -> lista de arquivos e barra de porcentagem
// menu.rs     -> menus
// output.rs   -> saída de comandos
// datetime.rs -> datas dos arquivos