//! Tipos usados pelo App.

use std::path::PathBuf;

use crate::{command::Comando, editor::Editor, input::LineInput, menu::Menu, shell::Output};

#[derive(Clone, Copy, PartialEq)]
pub enum Mark {
    Select, // *
    Copy,   // C
    Cut,    // X
    Delete, // D
}

#[derive(Clone)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub is_parent: bool,
    pub hidden: bool,
    pub size: Option<u64>,
    pub items: Option<usize>,
}

pub enum Mode {
    Normal,
    Input {
        prompt: String,
        line: LineInput,
        action: Comando,
    },
    Confirm {
        text: String,
        paths: Vec<PathBuf>,
    },
    Menu(Menu),
    Editor(Box<Editor>),
    Output(Box<Output>),
}
