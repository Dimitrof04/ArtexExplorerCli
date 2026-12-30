//! Todos os comandos do explorador. Quem executa é o `App::run`.

use std::path::PathBuf;

use crate::{app::Mark, archive};

#[derive(Clone)]
pub enum Comando {
    // navegação e seleção
    Move(isize), // negativo sobe, positivo desce
    First,
    Last,
    ToggleHidden,
    ToggleShortPath,
    ClearMarks,
    Open,
    GotoDir(String),
    Reload,
    Mark(Mark),      // marca/desmarca o item do cursor
    Clipboard(Mark), // c / x

    // arquivos
    Paste,
    Delete(Vec<PathBuf>),
    Rename(PathBuf, String), // item, nome novo
    New(String),
    RunCommand(String),

    // abrir prompts e confirmações
    AskNew,
    AskRename,
    AskGoto,
    AskCommand,
    AskDelete,
    AskArchive,

    // abrir menus
    OpenDisks,
    OpenLanguages,
    OpenUpdate,
    OpenUpdateDone,

    // opções escolhidas nos menus
    SetLang(String),
    System(PathBuf),
    Nano(PathBuf),
    Native(PathBuf, bool), // bool = somente leitura
    Run(PathBuf),
    Pack(Vec<PathBuf>, PathBuf, archive::Kind),
    Unpack(PathBuf),
    UpdInstall,
    UpdDowload,
    UpdRestart,
    CloseMenu,
}

impl Comando {
    /// Preenche o texto digitado no prompt (`Mode::Input`).
    pub fn with_text(self, text: String) -> Self {
        match self {
            Comando::GotoDir(_) => Comando::GotoDir(text),
            Comando::Rename(path, _) => Comando::Rename(path, text),
            Comando::New(_) => Comando::New(text),
            Comando::RunCommand(_) => Comando::RunCommand(text),
            other => other,
        }
    }
}