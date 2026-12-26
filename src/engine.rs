//! Cola de trabajos: ejecuta comandos ocultos, transmite su salida y permite cancelar.
use crate::sys;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub type Native = Box<dyn FnOnce(&Job) -> Result<(), String> + Send>;
pub enum Step {
    Cmd(String),
    Ps(String),
    /// Abre un programa o ajuste de Windows sin esperar a que termine
    Open(String),
    Native(Native),
    /// Como Native, pero puede lanzar programas y mostrar su salida
    Run(Box<dyn FnOnce(&Arc<Job>) -> Result<(), String> + Send>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Queued,
    Running,
    Ok,
    Warn,
    Cancelled,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Out,
    Command,
    Error,
    Good,
}

pub struct Job {
    pub title: String,
    pub lines: Mutex<Vec<(Kind, String)>>,
    progress: AtomicU32,
    state: Mutex<State>,
    pub cancel: AtomicBool,
    pub started: Mutex<Option<Instant>>,
    pub ended: Mutex<Option<Instant>>,
    pub reboot: bool,
}
impl Job {
    pub fn new(title: &str, reboot: bool) -> Arc<Job> {
        Arc::new(Job {
            title: title.into(),
            lines: Default::default(),
            progress: AtomicU32::new((-1f32).to_bits()),
            state: Mutex::new(State::Queued),
            cancel: AtomicBool::new(false),
            started: Mutex::new(None),
            ended: Mutex::new(None),
            reboot,
        })
    }
    pub fn state(&self) -> State {
        *self.state.lock().unwrap()
    }
    /// 0..1, o negativo si no se conoce
    pub fn progress(&self) -> f32 {
        f32::from_bits(self.progress.load(Relaxed))
    }
    pub fn set_progress(&self, v: f32) {
        self.progress.store(v.to_bits(), Relaxed)
    }
    pub fn log(&self, k: Kind, s: impl Into<String>) {
        let mut l = self.lines.lock().unwrap();
        if l.len() > 6000 {
            l.drain(0..1000);
        }
        l.push((k, s.into()));
    }
    pub fn seconds(&self) -> f32 {
        let Some(s) = *self.started.lock().unwrap() else { return 0.0 };
        let e = self.ended.lock().unwrap().unwrap_or_else(Instant::now);
        (e - s).as_secs_f32()
    }
    pub fn active(&self) -> bool {
        matches!(self.state(), State::Queued | State::Running)
    }
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Relaxed)
    }
}

type Msg = (Arc<Job>, Vec<Step>);
pub struct Engine {
    tx: Sender<Msg>,
    pub jobs: Mutex<Vec<Arc<Job>>>,
}
impl Engine {
    pub fn new() -> Arc<Engine> {
        let (tx, rx) = channel::<Msg>();
        std::thread::spawn(move || {
            for (job, steps) in rx {
                run_job(&job, steps);
            }
        });
        Arc::new(Engine { tx, jobs: Default::default() })
    }
    pub fn submit(&self, title: &str, reboot: bool, steps: Vec<Step>) -> Arc<Job> {
        let job = Job::new(title, reboot);
        self.jobs.lock().unwrap().push(job.clone());
        let _ = self.tx.send((job.clone(), steps));
        job
    }
    pub fn current(&self) -> Option<Arc<Job>> {
        let j = self.jobs.lock().unwrap();
        j.iter().find(|j| j.active()).or(j.last()).cloned()
    }
    pub fn pending(&self) -> usize {
        self.jobs.lock().unwrap().iter().filter(|j| j.active()).count()
    }
}

pub fn run_job(job: &Arc<Job>, steps: Vec<Step>) {
    if !job.cancelled() {
        *job.state.lock().unwrap() = State::Running;
    }
    *job.started.lock().unwrap() = Some(Instant::now());
    let mut failed = 0;
    for step in steps {
        if job.cancelled() {
            break;
        }
        job.set_progress(-1.0);
        let r = match step {
            Step::Cmd(c) => {
                job.log(Kind::Command, format!("> {c}"));
                let mut k = Command::new(sys::system32().join("cmd.exe"));
                k.raw_arg(format!("/D /S /C \"{c}\""));
                stream(job, k)
            }
            Step::Ps(c) => {
                job.log(Kind::Command, format!("PS> {c}"));
                let mut k = Command::new(sys::powershell());
                k.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "RemoteSigned", "-Command"]);
                k.arg(ps_wrap(&c));
                stream(job, k)
            }
            Step::Open(c) => {
                job.log(Kind::Command, format!("Abrir: {c}"));
                open(&c)
            }
            Step::Native(f) => f(job),
            Step::Run(f) => f(job),
        };
        if let Err(e) = r {
            if !job.cancelled() {
                failed += 1;
                job.log(Kind::Error, e);
            }
        }
    }
    let st = if job.cancelled() {
        job.log(Kind::Error, "Cancelado.");
        State::Cancelled
    } else if failed > 0 {
        job.log(Kind::Error, "Terminó con avisos. Revisa los mensajes de arriba.");
        State::Warn
    } else {
        job.log(Kind::Good, "Completado correctamente.");
        State::Ok
    };
    *job.ended.lock().unwrap() = Some(Instant::now());
    *job.state.lock().unwrap() = st;
    append_history(job, st);
}

pub fn ps_wrap(c: &str) -> String {
    format!(
        "[Console]::OutputEncoding=[Text.Encoding]::UTF8;$ProgressPreference='SilentlyContinue';$global:LASTEXITCODE=0;{c}\n;if(-not $?){{exit 1}};exit $LASTEXITCODE"
    )
}

/// Ejecuta PowerShell dentro de un trabajo. `env` permite pasar datos que no deben verse en el historial.
pub fn run_ps(job: &Arc<Job>, script: &str, env: &[(&str, &str)]) -> Result<(), String> {
    let mut k = Command::new(sys::powershell());
    k.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "RemoteSigned", "-Command"]).arg(ps_wrap(script));
    k.envs(env.iter().copied());
    stream(job, k)
}
pub fn run_exe(job: &Arc<Job>, exe: &std::path::Path, args: &str) -> Result<(), String> {
    let mut k = Command::new(exe);
    k.raw_arg(args);
    stream(job, k)
}

fn stream(job: &Arc<Job>, mut k: Command) -> Result<(), String> {
    k.current_dir(sys::system32())
        .env("PATH", sys::safe_path())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(sys::CREATE_NO_WINDOW);
    let mut ch = k.spawn().map_err(|e| format!("No se pudo iniciar: {e}"))?;
    let (o, e) = (ch.stdout.take().unwrap(), ch.stderr.take().unwrap());
    let (j1, j2) = (job.clone(), job.clone());
    let t1 = std::thread::spawn(move || pump(o, &j1, Kind::Out));
    let t2 = std::thread::spawn(move || pump(e, &j2, Kind::Error));
    let st = loop {
        if job.cancelled() {
            kill_tree(&mut ch);
        }
        match ch.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(40)),
            Err(e) => return Err(e.to_string()),
        }
    };
    // Si el comando dejó un proceso hijo con la salida abierta no nos quedamos esperando.
    let until = Instant::now() + std::time::Duration::from_secs(2);
    while !(t1.is_finished() && t2.is_finished()) && Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    match st.code() {
        Some(0) => Ok(()),
        Some(3010) => {
            job.log(Kind::Good, "Hecho. Reinicia el equipo para terminar.");
            Ok(())
        }
        c => Err(format!("El comando devolvió el código {}.", c.unwrap_or(-1))),
    }
}
fn kill_tree(ch: &mut Child) {
    let _ = Command::new(sys::system32().join("taskkill.exe"))
        .args(["/T", "/F", "/PID", &ch.id().to_string()])
        .creation_flags(sys::CREATE_NO_WINDOW)
        .output();
    let _ = ch.kill();
}

fn pump(mut r: impl Read, job: &Job, kind: Kind) {
    let mut buf = [0u8; 4096];
    let mut line: Vec<u8> = vec![];
    let mut last_pct = false;
    while let Ok(n) = r.read(&mut buf) {
        if n == 0 {
            break;
        }
        for &b in &buf[..n] {
            if b == b'\n' || b == b'\r' {
                flush(&mut line, job, kind, &mut last_pct);
            } else {
                line.push(b);
            }
        }
    }
    flush(&mut line, job, kind, &mut last_pct);
}
fn flush(line: &mut Vec<u8>, job: &Job, kind: Kind, last_pct: &mut bool) {
    let s = sys::decode_console(line).trim_end().replace('\u{8}', "");
    line.clear();
    if s.trim().is_empty() {
        return;
    }
    let pct = parse_percent(&s);
    if let Some(p) = pct {
        job.set_progress(p);
        // Las líneas de avance se reemplazan en vez de acumularse
        if *last_pct {
            let mut l = job.lines.lock().unwrap();
            if let Some(x) = l.last_mut() {
                x.1 = s;
                return;
            }
        }
    }
    *last_pct = pct.is_some();
    job.log(kind, s);
}
pub fn parse_percent(s: &str) -> Option<f32> {
    let i = s.find('%')?;
    let head = s[..i].trim_end();
    let num: String = head.chars().rev().take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',').collect();
    let num: String = num.chars().rev().collect::<String>().replace(',', ".");
    num.parse::<f32>().ok().filter(|v| (0.0..=100.0).contains(v)).map(|v| v / 100.0)
}

/// Abre documentos, consolas .msc, URIs ms-settings: o programas ("exe|argumentos").
pub fn open(target: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let (f, a) = target.split_once('|').unwrap_or((target, ""));
    let local = sys::system32().join(f);
    let f = if !f.contains(':') && local.exists() { local.to_string_lossy().into_owned() } else { f.to_string() };
    let dir = sys::system32();
    let r = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            std::ptr::null(),
            sys::wide(&f).as_ptr(),
            sys::wide(a).as_ptr(),
            sys::wide(&dir.to_string_lossy()).as_ptr(),
            1,
        )
    } as isize;
    if r > 32 { Ok(()) } else { Err(format!("Windows no pudo abrir «{f}» (código {r}). Puede que tu edición no lo incluya.")) }
}

/// Ejecuta PowerShell y devuelve su salida (para consultas internas).
pub fn ps_output(script: &str) -> Result<String, String> {
    let o = Command::new(sys::powershell())
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "RemoteSigned", "-Command"])
        .arg(ps_wrap(script))
        .env("PATH", sys::safe_path())
        .current_dir(sys::system32())
        .stdin(Stdio::null())
        .creation_flags(sys::CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(sys::decode_console(&o.stdout))
    } else {
        Err(sys::decode_console(&o.stderr).trim().to_string())
    }
}

pub fn history_path() -> std::path::PathBuf {
    sys::data_dir().join("historial.log")
}
fn append_history(job: &Job, st: State) {
    if cfg!(test) {
        return;
    }
    use std::io::Write;
    let s = match st {
        State::Ok => "OK",
        State::Warn => "AVISOS",
        _ => "CANCELADO",
    };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(history_path()) {
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let _ = writeln!(f, "=== {now} | {s} | {} | {:.0}s", job.title, job.seconds());
        for (_, l) in job.lines.lock().unwrap().iter() {
            let _ = writeln!(f, "    {l}");
        }
    }
}

#[cfg(test)]
mod t {
    use super::*;
    fn run(s: Vec<Step>) -> Arc<Job> {
        let j = Job::new("t", false);
        run_job(&j, s);
        j
    }
    #[test]
    fn porcentajes() {
        assert_eq!(parse_percent("[=====  20.0%   ]"), Some(0.2));
        assert_eq!(parse_percent("Comprobación 57% completada"), Some(0.57));
        assert_eq!(parse_percent("sin avance"), None);
        assert_eq!(parse_percent("%TEMP%"), None);
    }
    #[test]
    fn ejecuta_y_detecta_errores() {
        let j = run(vec![Step::Cmd("echo hola \"mundo\"".into())]);
        assert_eq!(j.state(), State::Ok);
        assert!(j.lines.lock().unwrap().iter().any(|l| l.1 == "hola \"mundo\""));
        assert_eq!(run(vec![Step::Cmd("exit /b 5".into())]).state(), State::Warn);
        let j = run(vec![Step::Ps("Write-Output \"año ñandú\"".into())]);
        assert_eq!(j.state(), State::Ok);
        assert!(j.lines.lock().unwrap().iter().any(|l| l.1 == "año ñandú"));
        assert_eq!(run(vec![Step::Ps("Get-Item C:\\no_existe_x".into())]).state(), State::Warn);
    }
    #[test]
    fn cancela() {
        let j = Job::new("t", false);
        let j2 = j.clone();
        let h = std::thread::spawn(move || run_job(&j2, vec![Step::Cmd("ping -n 30 127.0.0.1".into())]));
        std::thread::sleep(std::time::Duration::from_millis(700));
        j.cancel.store(true, Relaxed);
        h.join().unwrap();
        assert_eq!(j.state(), State::Cancelled);
        assert!(j.seconds() < 8.0);
    }
}
