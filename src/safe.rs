//! Isolamento de falhas: cada funcionalidade roda dentro de `run`.
//! Se der panic em uma (editor, zip, teclado...), vira só uma mensagem na barra
//! de status e o resto do programa continua funcionando.

use std::{
    panic::{self, AssertUnwindSafe},
    sync::Mutex,
};

static LAST_PANIC: Mutex<String> = Mutex::new(String::new());

/// Guarda a mensagem do panic em vez de imprimir (imprimir estragaria a tela).
pub fn install_hook() {
    panic::set_hook(Box::new(|info| {
        if let Ok(mut l) = LAST_PANIC.lock() {
            *l = info.to_string().replace('\n', " ");
        }
    }));
}

pub fn run<T>(label: &str, f: impl FnOnce() -> T) -> Result<T, String> {
    panic::catch_unwind(AssertUnwindSafe(f)).map_err(|_| {
        let msg = LAST_PANIC.lock().map(|l| l.clone()).unwrap_or_default();
        format!("[{}] erro interno: {}", label, msg)
    })
}
