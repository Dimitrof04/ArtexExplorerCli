//! Tarefas demoradas em segundo plano.

use std::thread;

use super::App;
use crate::{lang, safe};

impl App {
    /// Roda uma tarefa demorada em outra thread; o resultado volta em `poll`.
    pub(super) fn start_job(
        &mut self,
        label: String,
        f: impl FnOnce() -> Result<String, String> + Send + 'static,
    ) {
        if self.busy {
            self.status = lang::t("status.info.busy").into();
            return;
        }
        self.busy = true;
        self.status = lang::tf("status.info.working", &[&label]);
        let tx = self.job_tx.clone();
        thread::spawn(move || {
            let msg = match safe::run("empacotar", f) {
                Ok(Ok(m)) => m,
                Ok(Err(e)) => lang::tf("status.error.generic", &[&e]),
                Err(e) => e,
            };
            let _ = tx.send(msg);
        });
    }
}
