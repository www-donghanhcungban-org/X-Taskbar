//! Everything written outside the data folder: starting with Windows, the installed copy, and
//! the connection to Claude Code. All of it belongs to the current user and can be undone.
use crate::win::{call, Call};
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use windows::core::{w, Error, HSTRING};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::WindowsAndMessaging::*;
use x_taskbar_core::i18n::tr;
use x_taskbar_core::store::write_atomic;
use x_taskbar_core::APP;
use x_taskbar_platform::{apps, taskbar, util};

type Done = windows::core::Result<()>;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Task Manager's switch for it.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const REMOVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\X-Taskbar";

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
fn wrong(m: impl std::fmt::Display) -> Error {
    Error::new(E_FAIL, m.to_string())
}

pub fn autostart() -> bool {
    let off = util::reg_bytes(HKEY_CURRENT_USER, APPROVED, APP).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0));
    !off && util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some()
}
pub fn set_autostart(on: bool) -> Done {
    util::reg_delete(HKEY_CURRENT_USER, APPROVED, APP);
    if on {
        util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &format!("\"{}\"", exe().display()))
    } else {
        util::reg_delete(HKEY_CURRENT_USER, RUN, APP);
        Ok(())
    }
}

fn folder(var: &str, rest: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_default()).join(rest)
}
fn home() -> PathBuf {
    folder("LOCALAPPDATA", r"Programs\X-Taskbar")
}
fn shortcut() -> PathBuf {
    folder("APPDATA", r"Microsoft\Windows\Start Menu\Programs\X-Taskbar.lnk")
}

/// Ask the running copy to leave, and wait until its file is free.
fn stop(file: &Path) -> Done {
    call(Call::Quit);
    for _ in 0..60 {
        if !file.exists() || std::fs::OpenOptions::new().write(true).open(file).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(wrong(tr("X-Taskbar is still running")))
}

/// Copy this program to the user's programs, with a shortcut and an entry in Installed apps.
pub fn install() -> Done {
    // Shortcuts are written by a COM object.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let (from, to) = (exe(), home().join("x-taskbar.exe"));
    if from != to {
        stop(&to)?;
        std::fs::create_dir_all(home()).map_err(wrong)?;
        std::fs::copy(&from, &to).map_err(wrong)?;
    }
    let path = to.to_string_lossy();
    apps::write_link(&shortcut(), &path, "", tr("A shell for Windows 11"))?;
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    for (k, v) in [
        ("DisplayName", APP),
        ("DisplayVersion", env!("CARGO_PKG_VERSION")),
        ("Publisher", env!("CARGO_PKG_AUTHORS")),
        ("DisplayIcon", &path),
        ("InstallLocation", &home().to_string_lossy()),
        ("UninstallString", &format!("\"{path}\" --uninstall")),
    ] {
        util::reg_set_text(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    for (k, v) in [("EstimatedSize", size), ("NoModify", 1), ("NoRepair", 1)] {
        util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    if from != to {
        // From now on Windows starts the installed copy, not the downloaded one.
        if util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some() {
            util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &format!("\"{path}\""))?;
        }
        Command::new(&to).spawn().map_err(wrong)?;
    }
    Ok(())
}

/// After an update: *Installed apps* in Windows should show the version that is there now.
pub fn refresh() {
    let to = home().join("x-taskbar.exe");
    if exe() != to || util::reg_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion").is_none() {
        return;
    }
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    let _ = util::reg_set_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion", env!("CARGO_PKG_VERSION"));
    let _ = util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, "EstimatedSize", size);
}

/// Undo all of it. Settings and lists are deleted only when the user says so.
pub fn uninstall() -> Done {
    let ask = |text: &str, kind| unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(APP), kind | MB_SETFOREGROUND) };
    if ask(tr("Remove X-Taskbar from this computer?"), MB_YESNO | MB_ICONQUESTION) != IDYES {
        return Ok(());
    }
    let to = home().join("x-taskbar.exe");
    call(Call::Quit);
    std::thread::sleep(Duration::from_millis(1500));
    taskbar::restore();
    if saved_line().try_exists().map_err(wrong)? {
        claude_undo().map_err(wrong)?;
    }
    set_autostart(false)?;
    let _ = std::fs::remove_file(shortcut());
    crate::update::clean_beside(&to);
    util::reg_delete_tree(HKEY_CURRENT_USER, REMOVE);
    // A folder chosen by a variable may hold more than our files.
    let ours = std::env::var_os("X_TASKBAR_HOME").is_none() && util::data_dir().exists();
    if ours && ask(tr("Delete your settings, notes and lists too?"), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES {
        let _ = std::fs::remove_dir_all(util::data_dir());
    } else if ours {
        x_taskbar_core::store::forget(&util::data_dir());
    }
    ask(tr("X-Taskbar has been removed."), MB_OK | MB_ICONINFORMATION);
    if exe() == to {
        // A running program cannot delete itself, so a command does it a moment later:
        // this one file, and its folder if nothing else is in it.
        let line = format!("/C ping -n 4 127.0.0.1 >nul & del /q \"{}\" & rmdir \"{}\"", to.display(), home().display());
        Command::new("cmd.exe").raw_arg(line).current_dir(std::env::temp_dir()).creation_flags(CREATE_NO_WINDOW.0).spawn().map_err(wrong)?;
    } else {
        let _ = std::fs::remove_file(&to);
        let _ = std::fs::remove_dir(home());
    }
    Ok(())
}

pub fn failed(e: &Error) {
    if std::env::var_os("X_TASKBAR_TEST").is_some() {
        return eprintln!("{e}");
    }
    unsafe {
        MessageBoxW(None, &HSTRING::from(e.message()), w!("X-Taskbar"), MB_OK | MB_ICONERROR);
    }
}

// Claude Code tells its status line command how much of the limits is used. Being that command
// is the documented way to know, and needs no access to the user's account.

const FLAG: &str = "--claude-statusline";

fn claude_settings() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| folder("USERPROFILE", ".claude")).join("settings.json")
}
fn saved_line() -> PathBuf {
    backup_for(&claude_settings())
}

// The command runs in the Claude profile that installed it.
fn backup_for(settings: &Path) -> PathBuf {
    settings.with_extension("json.x-taskbar-status-backup")
}
fn read_settings() -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let p = claude_settings();
    match std::fs::read_to_string(&p) {
        Ok(t) if t.trim().is_empty() => Ok(Default::default()),
        Ok(t) => match serde_json::from_str(t.trim_start_matches('\u{feff}')) {
            Ok(serde_json::Value::Object(m)) => Ok(m),
            // Better not to touch a file we do not understand.
            _ => Err(format!("{}: {}", tr("This file cannot be read"), p.display())),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e.to_string()),
    }
}
fn write_settings(m: serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(m)).map_err(|e| e.to_string())?;
    write_atomic(&claude_settings(), (text + "\n").as_bytes()).map_err(|e| e.to_string())
}
fn line_of(m: &serde_json::Map<String, serde_json::Value>) -> Option<&str> {
    m.get("statusLine")?.get("command")?.as_str()
}
type Settings = serde_json::Map<String, serde_json::Value>;

fn our_command() -> String {
    let path = util::short_path(&exe()).replace('\\', "/");
    let path = if path.contains(' ') { format!("\"{path}\"") } else { path };
    format!("{path} {FLAG}")
}

pub fn claude_ready() -> bool {
    read_settings().is_ok_and(|m| line_of(&m) == Some(our_command().as_str()))
}

fn save_line(m: &mut Settings, command: &str, backup: &Path) -> Result<(), String> {
    if line_of(m) == Some(command) {
        return Ok(());
    }
    let mut previous = Settings::new();
    if let Some(value) = m.get("statusLine") {
        previous.insert("statusLine".into(), value.clone());
    }
    let mut line = m.get("statusLine").and_then(|l| l.as_object()).cloned().unwrap_or_default();
    line.insert("type".into(), "command".into());
    line.insert("command".into(), command.into());
    let record = serde_json::json!({"installed": line, "previous": previous});
    write_atomic(backup, record.to_string().as_bytes()).map_err(|e| e.to_string())?;
    m.insert("statusLine".into(), line.into());
    Ok(())
}

pub fn claude_setup() -> Result<(), String> {
    let mut m = read_settings()?;
    if !claude_settings().parent().is_some_and(|d| d.is_dir()) {
        return Err(tr("Claude Code was not found on this computer").into());
    }
    save_line(&mut m, &our_command(), &saved_line())?;
    write_settings(m)
}

fn read_backup(path: &Path) -> Result<Settings, String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    serde_json::from_slice(&data).map_err(|e| e.to_string())
}

fn restore_line(m: &mut Settings, command: &str, backup: &Path) -> Result<bool, String> {
    if line_of(m) != Some(command) {
        return Ok(false);
    }
    let record = read_backup(backup)?;
    if record.get("installed") != m.get("statusLine") {
        return Ok(false);
    }
    let previous = record.get("previous").and_then(|v| v.as_object()).ok_or_else(|| tr("This file cannot be read").to_string())?;
    if let Some(old) = previous.get("statusLine") {
        m.insert("statusLine".into(), old.clone());
    } else {
        m.shift_remove("statusLine");
    }
    Ok(true)
}

pub fn claude_undo() -> Result<(), String> {
    let _ = std::fs::remove_file(crate::jobs::claude_file());
    let mut m = read_settings()?;
    if restore_line(&mut m, &our_command(), &saved_line())? {
        write_settings(m)?;
        let _ = std::fs::remove_file(saved_line());
    }
    Ok(())
}

/// Windows would look in its own folder first and find the `bash` of its Linux subsystem there.
fn git_bash() -> Option<PathBuf> {
    let windows = std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()).to_lowercase();
    let path = std::env::var_os("PATH")?;
    let told = std::env::var_os("CLAUDE_CODE_GIT_BASH_PATH").map(PathBuf::from);
    let found = std::env::split_paths(&path).filter(|d| {
        let d = d.to_string_lossy().to_lowercase();
        !d.starts_with(&windows) && !d.contains("windowsapps")
    });
    told.into_iter().chain(found.map(|d| d.join("bash.exe"))).find(|p| p.is_file())
}

/// The status line itself: remember the limits, then print what the user's own line prints.
pub fn claude_line() {
    let mut json = String::new();
    let _ = std::io::stdin().read_to_string(&mut json);
    let plan = x_taskbar_core::usage::claude(&json, util::now());
    if plan.is_some() {
        let _ = write_atomic(&crate::jobs::claude_file(), json.as_bytes());
    }
    let backup = read_backup(&saved_line()).unwrap_or_default();
    if let Some(line) = backup.get("previous").and_then(|p| p.as_object()).and_then(line_of).filter(|l| !l.contains(FLAG)) {
        let bash = (std::env::var_os("MSYSTEM").is_some() || std::env::var_os("SHELL").is_some()).then(git_bash).flatten();
        let args = if bash.is_some() { &["-c"][..] } else { &["-NoProfile", "-Command"][..] };
        let mut c = Command::new(bash.unwrap_or("powershell.exe".into()));
        c.args(args).arg(line).stdin(Stdio::piped()).creation_flags(CREATE_NO_WINDOW.0);
        if let Ok(mut p) = c.spawn() {
            if let Some(mut i) = p.stdin.take() {
                let _ = i.write_all(json.as_bytes());
            }
            let _ = p.wait();
            return;
        }
    }
    let v: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
    let ai = x_taskbar_core::config::Config::load(&crate::app::file("config.toml")).ai;
    let left = if ai.count == x_taskbar_core::config::Count::Left { " left" } else { "" };
    let mut out = v.pointer("/model/display_name").and_then(|m| m.as_str()).unwrap_or("Claude").to_string();
    for w in plan.iter().flat_map(|p| &p.windows) {
        out += &format!(" · {} {:.0}%{left}", if w.length < 86400 { "5h" } else { "7d" }, ai.shown(w.used / 100.0) * 100.0);
    }
    println!("{out}");
}

#[cfg(test)]
mod tests {
    use super::*;
    const OURS: &str = "C:/Apps/x-taskbar.exe --claude-statusline";

    #[test]
    fn claude_profiles_keep_separate_commands() {
        let dir = std::env::temp_dir().join(format!("xt-profiles-{}", std::process::id()));
        let mut profiles = vec![];
        for name in ["first", "second"] {
            let backup = backup_for(&dir.join(name).join("settings.json"));
            let mut settings = Settings::new();
            settings.insert("statusLine".into(), serde_json::json!({"command":name}));
            save_line(&mut settings, OURS, &backup).unwrap();
            profiles.push((name, backup, settings));
        }
        for (name, backup, mut settings) in profiles {
            let record = read_backup(&backup).unwrap();
            assert_eq!(record["previous"]["statusLine"]["command"], name);
            assert!(restore_line(&mut settings, OURS, &backup).unwrap());
            assert_eq!(line_of(&settings), Some(name));
            std::fs::remove_file(&backup).unwrap();
            std::fs::remove_dir(dir.join(name)).unwrap();
        }
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn only_restore_an_unchanged_owned_line_with_a_valid_backup() {
        let dir = std::env::temp_dir().join(format!("xt-status-{}", std::process::id()));
        let path = dir.join("backup.json");
        for old in [None, Some("C:/Apps/smooth.exe --claude-statusline"), Some("C:/Apps/x-taskbar.exe --claude-statusline | custom")] {
            let mut m = Settings::new();
            if let Some(cmd) = old {
                m.insert("statusLine".into(), serde_json::json!({"type":"command","command":cmd,"padding":2}));
            }
            let original = m.clone();
            assert!(!restore_line(&mut m, OURS, &path).unwrap());
            assert_eq!(m, original);
            save_line(&mut m, OURS, &path).unwrap();
            save_line(&mut m, OURS, &path).unwrap();
            let owned = m.clone();
            m["statusLine"]["padding"] = 42.into();
            assert!(!restore_line(&mut m, OURS, &path).unwrap());
            m = owned.clone();
            m.insert("other".into(), true.into());
            assert!(restore_line(&mut m, OURS, &path).unwrap());
            assert_eq!(m.get("statusLine"), original.get("statusLine"));
            assert_eq!(m["other"], true);
            m = owned.clone();
            std::fs::write(&path, b"invalid").unwrap();
            assert!(restore_line(&mut m, OURS, &path).is_err());
            std::fs::remove_file(&path).unwrap();
            assert!(restore_line(&mut m, OURS, &path).is_err());
            assert_eq!(m, owned);
        }
        std::fs::remove_dir(dir).unwrap();
    }
}
