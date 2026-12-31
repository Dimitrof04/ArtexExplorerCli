//! Roda um comando em segundo plano e guarda a saída para mostrar na janelinha.

use std::{
    io::{self, Read, Write},
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver, Sender},
    thread,
};

use crate::lang;

/// Máximo de linhas guardadas (as mais antigas vão sendo descartadas).
const MAX_LINES: usize = 5000;

enum Msg {
    Text(String),
    Eof,
}

enum Esc {
    None,
    Start,
    Csi(String),
    Osc,
}

pub struct Output {
    pub title: String,
    /// Linhas já terminadas.
    pub lines: Vec<String>,
    /// Quantas linhas acima do fim a janela está (0 = acompanhando o fim).
    pub scroll: usize,
    /// Texto que o usuário está digitando para enviar ao programa.
    pub input: String,
    /// `None` = ainda rodando; `Some(texto)` = terminou (ok / exit N / cancelado).
    pub exit: Option<String>,

    cur: Vec<char>,
    col: usize,
    esc: Esc,
    rx: Receiver<Msg>,
    child: Child,
    stdin: Option<ChildStdin>,
    eofs: u8,
    killed: bool,
    echo: bool,
}

// ---------------------------------------------------------------- comando

fn plain_cmd(cmd: &str) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new("cmd");
        c.arg("/C").raw_arg(cmd);
        c
    }
    #[cfg(not(windows))]
    {
        let mut c = Command::new("sh");
        c.arg("-c").arg(cmd);
        c
    }
}

/// Linux: `script` dá um pseudo-terminal ao programa. Assim pacman, apt, etc.
/// desenham barra de progresso e pedem confirmação como num terminal de verdade.
#[cfg(target_os = "linux")]
fn pty_cmd(cmd: &str) -> Command {
    let mut c = Command::new("script");
    c.args(["-qfec", cmd, "/dev/null"]);
    c
}

fn pump(mut r: impl Read + Send + 'static, tx: Sender<Msg>) {
    thread::spawn(move || {
        let mut buf = [0u8; 4096];
        let mut pend: Vec<u8> = Vec::new();
        loop {
            let n = match r.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            pend.extend_from_slice(&buf[..n]);
            // não corta um caractere UTF-8 no meio
            let valid = match std::str::from_utf8(&pend) {
                Ok(_) => pend.len(),
                Err(e) if e.error_len().is_none() => e.valid_up_to(),
                Err(_) => pend.len(),
            };
            let chunk: Vec<u8> = pend.drain(..valid).collect();
            if !chunk.is_empty() {
                let _ = tx.send(Msg::Text(String::from_utf8_lossy(&chunk).into_owned()));
            }
        }
        let _ = tx.send(Msg::Eof);
    });
}

impl Output {
    pub fn start(cmd: &str, cwd: &Path) -> io::Result<Output> {
        let spawn = |mut c: Command| {
            c.current_dir(cwd)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            c.spawn()
        };

        #[cfg(target_os = "linux")]
        let (mut child, pty) = match spawn(pty_cmd(cmd)) {
            Ok(c) => (c, true),
            // sem `script` instalado: cai para o modo simples
            Err(e) if e.kind() == io::ErrorKind::NotFound => (spawn(plain_cmd(cmd))?, false),
            Err(e) => return Err(e),
        };
        #[cfg(not(target_os = "linux"))]
        let (mut child, pty) = (spawn(plain_cmd(cmd))?, false);

        let (tx, rx) = mpsc::channel();
        if let Some(o) = child.stdout.take() {
            pump(o, tx.clone());
        }
        if let Some(e) = child.stderr.take() {
            pump(e, tx);
        } else {
            let _ = tx.send(Msg::Eof);
        }
        let stdin = child.stdin.take();

        Ok(Output {
            title: cmd.to_string(),
            lines: Vec::new(),
            scroll: 0,
            input: String::new(),
            exit: None,
            cur: Vec::new(),
            col: 0,
            esc: Esc::None,
            rx,
            child,
            stdin,
            eofs: 0,
            killed: false,
            // com pty o próprio terminal virtual já repete o que é digitado
            echo: !pty,
        })
    }

    pub fn is_running(&self) -> bool {
        self.exit.is_none()
    }

    /// Chamado a cada volta do loop. true = chegou algo novo (redesenhar).
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Ok(m) = self.rx.try_recv() {
            changed = true;
            match m {
                Msg::Text(s) => self.feed(&s),
                Msg::Eof => self.eofs += 1,
            }
        }
        if self.eofs >= 2 && self.exit.is_none() {
            let st = self.child.wait();
            self.stdin = None;
            self.exit = Some(if self.killed {
                lang::t("ui.output.cancelled").into()
            } else {
                match st {
                    Ok(s) if s.success() => lang::t("ui.output.ok").into(),
                    Ok(s) => lang::tf("ui.output.exit", &[&s.code().unwrap_or(-1)]),
                    Err(e) => lang::tf("status.error.run", &[&e]),
                }
            });
            changed = true;
        }
        changed
    }

    pub fn kill(&mut self) {
        if self.exit.is_none() && !self.killed {
            self.killed = true;
            let _ = self.child.kill();
        }
    }

    /// Envia o que foi digitado (+ Enter) para o programa.
    pub fn send_input(&mut self) {
        let text = std::mem::take(&mut self.input);
        if let Some(si) = self.stdin.as_mut() {
            let _ = si.write_all(text.as_bytes());
            let _ = si.write_all(b"\n");
            let _ = si.flush();
        }
        if self.echo {
            self.feed(&format!("{}\n", text));
        }
    }

    pub fn scroll_up(&mut self, n: usize) {
        self.scroll = (self.scroll + n).min(self.lines.len());
    }

    pub fn scroll_down(&mut self, n: usize) {
        self.scroll = self.scroll.saturating_sub(n);
    }

    /// A linha que ainda está sendo escrita (barra de progresso, prompt...).
    pub fn live_line(&self) -> String {
        self.cur.iter().collect()
    }

    /// None = ainda rodando; Some(true) = terminou sem erro
    pub fn finished(&mut self) -> Option<bool> {
        self.exit.as_ref()?;
        let status = self.child.try_wait().ok()??;
        Some(status.success())
    }

    /// Texto da linha de status enquanto a janela está aberta.
    #[allow(dead_code)]
    pub fn status_line(&self) -> String {
        if self.is_running() {
            format!("> {}_", self.input)
        } else {
            lang::t("ui.output.hint_done").into()
        }
    }

    // ------------------------------------------------ interpretação do texto

    fn feed(&mut self, s: &str) {
        for c in s.chars() {
            self.put(c);
        }
    }

    fn put(&mut self, c: char) {
        match std::mem::replace(&mut self.esc, Esc::None) {
            Esc::None => self.plain(c),
            Esc::Start => match c {
                '[' => self.esc = Esc::Csi(String::new()),
                ']' => self.esc = Esc::Osc,
                _ => {}
            },
            Esc::Csi(mut p) => {
                if ('\u{40}'..='\u{7e}').contains(&c) {
                    self.csi(&p, c);
                } else {
                    p.push(c);
                    self.esc = Esc::Csi(p);
                }
            }
            Esc::Osc => match c {
                '\u{7}' => {}
                '\u{1b}' => self.esc = Esc::Start,
                _ => self.esc = Esc::Osc,
            },
        }
    }

    fn plain(&mut self, c: char) {
        match c {
            '\n' => self.newline(),
            '\r' => self.col = 0,
            '\u{8}' => self.col = self.col.saturating_sub(1),
            '\t' => {
                for _ in 0..(8 - self.col % 8) {
                    self.write(' ');
                }
            }
            '\u{1b}' => self.esc = Esc::Start,
            c if c.is_control() => {}
            c => self.write(c),
        }
    }

    /// Sequências `ESC [ ...`: cores e cursor são ignorados; só o que muda o texto.
    fn csi(&mut self, p: &str, f: char) {
        let n = p.parse::<usize>().unwrap_or(1).max(1);
        match f {
            'K' => match p {
                "" | "0" => self.cur.truncate(self.col),
                "2" => self.cur.clear(),
                _ => {}
            },
            'G' => self.col = n - 1,
            'C' => self.col += n,
            'D' => self.col = self.col.saturating_sub(n),
            _ => {}
        }
    }

    fn write(&mut self, c: char) {
        while self.cur.len() < self.col {
            self.cur.push(' ');
        }
        if self.col < self.cur.len() {
            self.cur[self.col] = c;
        } else {
            self.cur.push(c);
        }
        self.col += 1;
    }

    fn newline(&mut self) {
        self.lines.push(self.cur.drain(..).collect());
        self.col = 0;
        if self.scroll > 0 {
            self.scroll += 1; // mantém a posição de quem está lendo mais acima
        }
        if self.lines.len() > MAX_LINES {
            let extra = self.lines.len() - MAX_LINES;
            self.lines.drain(..extra);
        }
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        if self.exit.is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}
