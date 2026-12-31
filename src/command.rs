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
    Find(String),
    FindIn(String, bool), // nome, true = descendentes (recursivo)
    Reveal(PathBuf),
    Paste,
    PasteConflict(crate::menu::PasteJob, crate::menu::Conflict),
    Delete(Vec<PathBuf>),
    Rename(PathBuf, String), // item, nome novo
    New(String),
    RunCommand(String),
    ExecuteCommand(String),

    // abrir prompts e confirmações
    AskFind,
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
            Comando::Find(_) => Comando::Find(text),
            Comando::RunCommand(_) => Comando::RunCommand(text),
            Comando::ExecuteCommand(_) => Comando::ExecuteCommand(text),
            other => other,
        }
    }
}

type Criar = fn(&str) -> Comando;

/// Nome digitado -> comando. Os nomes ficam em minúsculas.
pub const COMANDOS_USUARIO: &[(&str, Criar)] = &[
    ("askgotodir", |a| if a.is_empty() { Comando::AskGoto } else { Comando::GotoDir(a.into()) }),
    ("askruncommand", |a| if a.is_empty() { Comando::AskCommand } else { Comando::RunCommand(a.into()) }),
    ("asknew", |a| if a.is_empty() { Comando::AskNew } else { Comando::New(a.into()) }),
    ("askrename", |_| Comando::AskRename),
    ("askdelete", |_| Comando::AskDelete), // mantém a confirmação
    ("askfind", |_| Comando::AskFind),
    ("find", |a| if a.is_empty() { Comando::AskFind } else { Comando::Find(a.into()) }),
    ("gotodir", |a| if a.is_empty() { Comando::AskGoto } else { Comando::GotoDir(a.into()) }),
    ("runcommand", |a| if a.is_empty() { Comando::AskCommand } else { Comando::RunCommand(a.into()) }),
    ("new", |a| if a.is_empty() { Comando::AskNew } else { Comando::New(a.into()) }),
    ("rename", |a| {
        if a.is_empty() {
            Comando::AskRename
        } else if let Some((old, new)) = a.split_once(' ') {
            Comando::Rename(PathBuf::from(old), new.trim().into())
        } else {
            Comando::Rename(PathBuf::new(), a.into())
        }
    }),
    ("delete", |a| {
        if a.is_empty() {
            Comando::AskDelete
        } else {
            Comando::Delete(vec![PathBuf::from(a)])
        }
    }),
    ("reload", |_| Comando::Reload),
    ("hidden", |_| Comando::ToggleHidden),
    ("disks", |_| Comando::OpenDisks),
    ("lang", |_| Comando::OpenLanguages),
    ("open-update-menu", |_| Comando::OpenUpdate),
    ("update", |_| Comando::UpdInstall),
    ("open-releases", |_| Comando::UpdDowload),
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

#[cfg(test)]
mod tests {
    use super::Comando;

    #[test]
    fn parses_find_with_and_without_name() {
        assert!(matches!(Comando::parse("Find Pitou"), Some(Comando::Find(n)) if n == "Pitou"));
        assert!(matches!(Comando::parse("find .md"), Some(Comando::Find(n)) if n == ".md"));
        assert!(matches!(Comando::parse("Find"), Some(Comando::AskFind)));
    }
}