//! Todos os comandos do explorador. Quem executa é o `App::run`.

use std::path::PathBuf;

use crate::{app::Mark, archive, update};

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
    ExecuteCommand(String),

    // abrir prompts e confirmações
    AskNew,
    AskRename,
    AskGoto,
    AskCommand,
    AskDelete,
    AskArchive,
    AskArtexCommand,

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
            Comando::ExecuteCommand(_) => Comando::ExecuteCommand(text),
            other => other,
        }
    }
}

type Criar = fn(&str) -> Comando;

/// Nome digitado -> comando. Os nomes ficam em minúsculas.
pub const COMANDOS_USUARIO: &[(&str, Criar)] = &[
    ("gotodir", |a| if a.is_empty() { Comando::AskGoto } else { Comando::GotoDir(a.into()) }),
    ("runcommand", |a| if a.is_empty() { Comando::AskCommand } else { Comando::RunCommand(a.into()) }),
    ("new", |a| if a.is_empty() { Comando::AskNew } else { Comando::New(a.into()) }),
    ("rename", |_| Comando::AskRename),
    ("delete", |_| Comando::AskDelete), // mantém a confirmação
    ("reload", |_| Comando::Reload),
    ("hidden", |_| Comando::ToggleHidden),
    ("disks", |_| Comando::OpenDisks),
    ("lang", |_| Comando::OpenLanguages),
    ("update", |_| Comando::OpenUpdate),
    ("open-releases", |_| {
        Comando::System(update::RELEASES_URL.into())
    }),
];

impl Comando {
    pub fn parse(texto: &str) -> Option<Comando> {
        let texto = texto.trim().trim_start_matches('/');
        let (nome, args) = texto.split_once(' ').unwrap_or((texto, ""));
        let nome = nome.to_lowercase();
        COMANDOS_USUARIO
            .iter()
            .find(|(n, _)| *n == nome)
            .map(|(_, criar)| criar(args.trim()))
    }
}