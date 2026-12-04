//! Where commands come from: a Unix socket or a script file, one JSON command per line, and the reply written back.

use super::*;

/// Where commands come from.
#[derive(Debug, Clone)]
pub enum Listener {
    Socket(PathBuf),
    Script(PathBuf),
}

impl Hash for Listener {
    // One listener per source for the whole run: opening another patch
    // keeps it going.
    fn hash<H: Hasher>(&self, state: &mut H) {
        "loom-app control".hash(state);
        match self {
            Self::Socket(path) => ("socket", path).hash(state),
            Self::Script(path) => ("script", path).hash(state),
        }
    }
}

/// Removes the control sockets, as the app exits. The listener threads
/// would remove them too, but the process may end first.
pub fn close(listeners: &[Listener]) {
    for listener in listeners {
        if let Listener::Socket(path) = listener {
            remove_socket(path);
        }
    }
}

/// Removes a socket file, and never any other kind of file: a mistaken
/// `--control` path must not delete a user's file.
pub(super) fn remove_socket(path: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileTypeExt;
        if std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_socket()) {
            let _ = std::fs::remove_file(path);
        }
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// How long a listener waits for the app to answer one command.
#[derive(Debug, Clone, Copy)]
pub(super) struct Waits {
    /// For a command that opens a patch: a look and a check can take 30 s each.
    pub(super) open: Duration,
    /// For every other command.
    pub(super) other: Duration,
}

impl Waits {
    /// Those of a listener.
    pub(super) const REAL: Self = Self {
        open: Duration::from_secs(90),
        other: Duration::from_secs(60),
    };

    /// That for `command`.
    pub(super) fn of(&self, command: &Command) -> Duration {
        let opens = match command {
            Command::Open { .. } => true,
            Command::Toolbar { button } => button == crate::question::Answer::OpenAnyway.name(),
            _ => false,
        };
        if opens { self.open } else { self.other }
    }
}

/// Where a listener hands each call: the outlet of the control channel's
/// watcher, which wakes the loop through the runtime's waker (the event
/// loop's proxy under the window shell). Its handle lives on the `App`, so
/// the outlet closes when the app does.
pub(super) type Outlet = crate::watcher::Outlet<Call>;

#[cfg(unix)]
pub(super) fn listen(path: &std::path::Path, outlet: &Outlet) {
    use std::os::unix::fs::FileTypeExt;
    // A socket left by an earlier run is replaced; one that answers, and any other
    // file, are not.
    if let Ok(meta) = std::fs::symlink_metadata(path) {
        if meta.file_type().is_socket() {
            if std::os::unix::net::UnixStream::connect(path).is_ok() {
                eprintln!("loom-app: control: Another app is listening at {}.", path.display());
                return;
            }
            remove_socket(path);
        } else {
            eprintln!("loom-app: control: {} exists and is not a socket", path.display());
            return;
        }
    }
    let listener = match bind_private(path) {
        Ok(listener) => listener,
        Err(e) => {
            eprintln!("loom-app: control socket {}: {e}", path.display());
            return;
        }
    };
    eprintln!("loom-app: control channel on {}", path.display());
    // Poll, so the thread ends when the app closes.
    let _ = listener.set_nonblocking(true);
    while !outlet.is_closed() {
        match listener.accept() {
            Ok((stream, _)) => {
                let _ = stream.set_nonblocking(false);
                if let Ok(reader) = stream.try_clone() {
                    serve(BufReader::new(reader), stream, outlet, None);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => {
                eprintln!("loom-app: control socket: {e}");
                break;
            }
        }
    }
    remove_socket(path);
}

/// Binds a socket at `path` that only this user can connect to (rule 15). It is bound
/// in a new folder that only this user can open, given mode 0600 there, and then linked
/// to `path` in one step. So it has mode 0600 from the moment another user could reach
/// it, whatever the umask, and the process's umask, which every thread shares, is not
/// changed. A file at `path` is never replaced: the link fails instead (rule 13).
#[cfg(unix)]
pub(super) fn bind_private(path: &std::path::Path) -> std::io::Result<std::os::unix::net::UnixListener> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    use std::os::unix::net::{SocketAddr, UnixListener};
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    SocketAddr::from_pathname(path)?;
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => std::path::Path::new("."),
    };
    // A new folder: one that is there already is never used, as another user may have
    // made it. The name is short, as a socket's path has a limit, and the path inside
    // it is checked against that limit before the folder is made.
    let mut made = None;
    for _ in 0..100 {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let folder = parent.join(format!(".l{}-{n}", std::process::id()));
        SocketAddr::from_pathname(folder.join("s"))?;
        match std::fs::DirBuilder::new().mode(0o700).create(&folder) {
            Ok(()) => {
                made = Some(folder);
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    let folder = made.ok_or_else(|| std::io::Error::from(std::io::ErrorKind::AlreadyExists))?;
    let inside = folder.join("s");
    let bound = (|| {
        // The umask can only take bits away from 0700, and this sets it exactly.
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700))?;
        let listener = UnixListener::bind(&inside)?;
        std::fs::set_permissions(&inside, std::fs::Permissions::from_mode(0o600))?;
        // A link, not a rename: a rename would replace a file put at `path` since
        // `listen` looked there.
        std::fs::hard_link(&inside, path).map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => {
                std::io::Error::new(std::io::ErrorKind::AddrInUse, "a file was put at that path meanwhile")
            }
            _ => e,
        })?;
        Ok(listener)
    })();
    let _ = std::fs::remove_file(&inside);
    let _ = std::fs::remove_dir(&folder);
    bound
}

#[cfg(not(unix))]
pub(super) fn listen(_path: &std::path::Path, _outlet: &Outlet) {
    eprintln!("loom-app: --control needs Unix domain sockets, which this platform lacks; use --control-script");
}

/// Reads a variable for a script (`None` on the socket, rule V1).
pub(super) type Env<'a> = Option<&'a dyn Fn(&str) -> Option<String>>;

/// The exit status the app ends with, set when a script stops early
/// (Script variables, V4). 0 until then.
pub(super) static EXIT_STATUS: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// Exit status for a script that could not run, as for `loom analyze`.
pub(super) const COULD_NOT_RUN: i32 = 2;

/// The exit status a script asked for, or 0.
pub fn exit_status() -> i32 {
    EXIT_STATUS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Reads commands line by line, has the app run each one, and writes each
/// reply as a line. Returns when the input ends or the app closes. With
/// `env`, `${NAME}` in string values is replaced first, and an unset
/// variable ends the script and quits the app with status 2.
pub(super) fn serve(input: impl BufRead, mut output: impl Write, outlet: &Outlet, env: Env) {
    for line in input.lines() {
        let Ok(line) = line else { return };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let (id, answer, vars, stop) = run_line(line, outlet, env);
        let mut reply = Map::new();
        if let Some(id) = id {
            reply.insert("id".to_string(), id);
        }
        match answer {
            Ok(fields) => {
                reply.insert("ok".to_string(), Value::Bool(true));
                reply.extend(fields);
            }
            Err(error) => {
                reply.insert("ok".to_string(), Value::Bool(false));
                reply.insert("error".to_string(), Value::String(error));
            }
        }
        if !vars.is_empty() {
            reply.insert("vars".to_string(), Value::Object(vars));
        }
        let write_failed = writeln!(output, "{}", Value::Object(reply)).is_err() || output.flush().is_err();
        // A script that must stop still quits with its status, even when
        // its reply could not be written (stdout closed).
        if stop {
            EXIT_STATUS.store(COULD_NOT_RUN, std::sync::atomic::Ordering::Relaxed);
            let _ = send(Command::Quit, outlet, Waits::REAL);
            return;
        }
        if write_failed {
            return;
        }
        if outlet.is_closed() {
            return;
        }
    }
}

/// Parses one line and gets its answer, with the variables it used, and
/// whether the script must stop because one was unset.
pub(super) fn run_line(line: &str, outlet: &Outlet, env: Env) -> (Option<Value>, Answer, Map<String, Value>, bool) {
    let mut value: Value = match serde_json::from_str(line) {
        Ok(value) => value,
        Err(e) => return (None, Err(format!("not JSON: {e}")), Map::new(), false),
    };
    let id = value.as_object_mut().and_then(|v| v.remove("id"));
    let vars = match env.map(|env| crate::script_vars::substitute(&mut value, &env)) {
        Some(Err(unset)) => return (id, Err(format!("{unset}; the script stops here")), Map::new(), true),
        Some(Ok(vars)) => vars,
        None => Map::new(),
    };
    let command: Command = match serde_json::from_value(value) {
        Ok(command) => command,
        Err(e) => return (id, Err(e.to_string()), vars, false),
    };
    (id, send(command, outlet, Waits::REAL), vars, false)
}

/// The control channel's watcher: runs the listener on the watcher's own
/// thread and hands each call to the app through `outlet`, waiting for
/// room, since every call must arrive. One call is in flight at a time
/// anyway: the listener waits for each answer before it reads the next
/// line (rule 5). Returns when the input ends or the app closes.
pub fn watch(listener: &Listener, outlet: Outlet) {
    match listener {
        Listener::Script(path) => match std::fs::File::open(path) {
            Ok(file) => {
                // Only a script reads the environment (V1).
                let env = |name: &str| std::env::var(name).ok();
                serve(BufReader::new(file), std::io::stdout(), &outlet, Some(&env));
            }
            Err(e) => eprintln!("loom-app: control script {}: {e}", path.display()),
        },
        Listener::Socket(path) => listen(path, &outlet),
    }
}

/// Has the app run one command and waits for its answer, as long as `waits` says.
pub(super) fn send(command: Command, outlet: &Outlet, waits: Waits) -> Answer {
    if let Command::Wait { ms } = command {
        std::thread::sleep(Duration::from_millis(ms));
        return Ok(Map::new());
    }
    let wait = waits.of(&command);
    let (sender, receiver) = std::sync::mpsc::channel();
    let call = Call {
        command,
        reply: Reply(Arc::new(Mutex::new(Some(sender)))),
    };
    if !outlet.send(call) {
        return Err("the app closed".to_string());
    }
    receiver
        .recv_timeout(wait)
        .unwrap_or_else(|_| Err("the app did not answer".to_string()))
}
