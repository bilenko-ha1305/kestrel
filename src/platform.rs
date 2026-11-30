//! The few things that differ between macOS, Windows and Linux.

use std::ffi::OsStr;
use std::path::PathBuf;
use std::process::Command;

/// The user's home folder ($HOME, or %USERPROFILE% on Windows).
pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_default()
}

/// A background command. On Windows it gets no console window of its own
/// (otherwise every git call would flash one, since the app is a GUI program).
pub fn command(program: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

/// Opens a file with its default app.
pub fn open_path(path: &std::path::Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let mut c = Command::new("open");
    #[cfg(windows)]
    let mut c = Command::new("explorer");
    #[cfg(not(any(target_os = "macos", windows)))]
    let mut c = Command::new("xdg-open");
    c.arg(path).spawn().map(|_| ()).map_err(|e| format!("Could not open {}: {e}", path.display()))
}

// run_in_terminal: runs `program args` in a new, visible terminal window with `env` set.
// Used for interactive steps the app can't do itself, like signing in to Claude Code.

#[cfg(target_os = "macos")]
pub fn run_in_terminal(program: &OsStr, args: &[&str], env: &[(&str, &str)]) -> Result<(), String> {
    let q = |s: &str| format!("'{}'", s.replace('\'', "'\\''"));
    let mut line: Vec<String> = env.iter().map(|(k, v)| format!("{k}={}", q(v))).collect();
    line.push(q(&program.to_string_lossy()));
    line.extend(args.iter().map(|a| q(a)));
    let line = line.join(" ");
    let script = format!(
        "tell application \"Terminal\"\n activate\n do script \"{}\"\nend tell",
        line.replace('\\', "\\\\").replace('"', "\\\"")
    );
    let st = Command::new("osascript").args(["-e", &script]).status().map_err(|e| e.to_string())?;
    if st.success() { Ok(()) } else { Err("Could not open Terminal".into()) }
}

#[cfg(windows)]
pub fn run_in_terminal(program: &OsStr, args: &[&str], env: &[(&str, &str)]) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
    Command::new(program)
        .args(args)
        .envs(env.iter().copied())
        .creation_flags(CREATE_NEW_CONSOLE)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open a console: {e}"))
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn run_in_terminal(program: &OsStr, args: &[&str], env: &[(&str, &str)]) -> Result<(), String> {
    // `env` sets the variables even for terminals that start the command
    // from a server process (gnome-terminal) instead of inheriting ours.
    let mut cmd: Vec<String> = vec!["env".into()];
    cmd.extend(env.iter().map(|(k, v)| format!("{k}={v}")));
    cmd.push(program.to_string_lossy().into_owned());
    cmd.extend(args.iter().map(|a| a.to_string()));
    let terminals: [(&str, &[&str]); 7] = [
        ("x-terminal-emulator", &["-e"]),
        ("gnome-terminal", &["--"]),
        ("konsole", &["-e"]),
        ("xfce4-terminal", &["-x"]),
        ("kitty", &[]),
        ("alacritty", &["-e"]),
        ("xterm", &["-e"]),
    ];
    for (term, flag) in terminals {
        if Command::new(term).args(flag).args(&cmd).spawn().is_ok() {
            return Ok(());
        }
    }
    Err(format!("No terminal found. Run this yourself: {}", cmd.join(" ")))
}

/// Shows a system notification (Notification Center, Windows toast, or the Linux desktop's daemon).
/// Runs on its own thread: showing can block for a moment.
pub fn notify(title: String, body: String) {
    std::thread::spawn(move || {
        #[cfg(target_os = "macos")]
        {
            static INIT: std::sync::Once = std::sync::Once::new();
            // Attributes notifications to Kestrel.app (falls back to a system default when not bundled).
            INIT.call_once(|| {
                let _ = notify_rust::set_application("app.kestrel.desktop");
            });
        }
        let _ = notify_rust::Notification::new().appname("Kestrel").summary(&title).body(&body).show();
    });
}
