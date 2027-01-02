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
    Editor(PathBuf, crate::open::Editor),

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
    OpenThemes,
    OpenThemeCategory(String),

    // opções escolhidas nos menus
    SetLang(String),
    SetTheme(String), // nome do tema ou "Default"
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

/// Separa o primeiro argumento, aceitando aspas: "meu arquivo" resto
fn primeiro_arg(a: &str) -> (&str, &str) {
    if let Some((nome, resto)) = a.strip_prefix('"').and_then(|s| s.split_once('"')) {
        return (nome, resto.trim());
    }
    let (nome, resto) = a.split_once(' ').unwrap_or((a, ""));
    (nome, resto.trim())
}

fn sem_aspas(a: &str) -> &str {
    a.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(a)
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
            return Comando::AskRename;
        }
        let (antigo, novo) = primeiro_arg(a);
        if novo.is_empty() {
            Comando::Rename(PathBuf::new(), antigo.into()) // item do cursor
        } else {
            Comando::Rename(PathBuf::from(antigo), sem_aspas(novo).into())
        }
    }),
    ("delete", |a| {
        if a.is_empty() {
            Comando::AskDelete
        } else {
            Comando::Delete(vec![PathBuf::from(sem_aspas(a))])
        }
    }),
    ("reload", |_| Comando::Reload),
    ("hidden", |_| Comando::ToggleHidden),
    ("theme", |a| if a.is_empty() { Comando::OpenThemes } else { Comando::SetTheme(a.into()) }),
    ("disks", |_| Comando::OpenDisks),
    ("lang", |a| if a.is_empty() { Comando::OpenLanguages } else { Comando::SetLang(a.into()) }),
    ("move", |a| Comando::Move(a.parse().unwrap_or(0))),
    ("first", |_| Comando::First),
    ("last", |_| Comando::Last),
    ("shortpath", |_| Comando::ToggleShortPath),
    ("mark", |_| Comando::Mark(Mark::Select)),
    ("clearmarks", |_| Comando::ClearMarks),
    ("open", |_| Comando::Open),
    ("findhere", |a| if a.is_empty() { Comando::AskFind } else { Comando::FindIn(a.into(), false) }),
    ("findall", |a| if a.is_empty() { Comando::AskFind } else { Comando::FindIn(a.into(), true) }),
    ("reveal", |a| Comando::Reveal(PathBuf::from(sem_aspas(a)))),
    ("themecategory", |a| if a.is_empty() { Comando::OpenThemes } else { Comando::OpenThemeCategory(a.into()) }),
    ("askcommand", |_| Comando::AskCommand), // o usuário é quem digita
    ("askartexcommand", |_| Comando::AskArtexCommand),
    ("open-update-done", |_| Comando::OpenUpdateDone),
    ("restart", |_| Comando::UpdRestart),
    ("closemenu", |_| Comando::CloseMenu),
    ("open-update-menu", |_| Comando::OpenUpdate),
    ("update", |_| Comando::UpdInstall),
    ("open-releases", |_| Comando::UpdDowload),
];

/// Únicos nomes aceitos de plugins e do AutoStart (sem operações de arquivo).
const PERMITIDOS_PLUGIN: &[&str] = &[
    "move", "first", "last", "hidden", "shortpath", "mark", "clearmarks", "open", "reload",
    "gotodir", "find", "findhere", "findall", "reveal", "theme", "themecategory", "lang",
    "disks", "askfind", "askgotodir", "askcommand", "askartexcommand", "open-update-menu",
    "open-update-done", "update", "open-releases", "restart", "closemenu",
];

impl Comando {
    /// Como `parse`, mas recusa tudo que não está em `PERMITIDOS_PLUGIN`.
    pub fn parse_plugin(texto: &str) -> Option<Comando> {
        let texto = texto.trim().trim_start_matches('/');
        let nome = texto.split(' ').next().unwrap_or("").to_lowercase();
        if !PERMITIDOS_PLUGIN.contains(&nome.as_str()) {
            return None;
        }
        Self::parse(texto)
    }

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