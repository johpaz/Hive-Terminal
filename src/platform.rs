//! Lo que cambia entre Linux, macOS y Windows y no pertenece a un solo módulo.
use gpui::Modifiers;
use std::{
    ffi::OsStr,
    io,
    path::{Path, PathBuf},
    process::Command,
};

/// Un programa auxiliar, como git. En Windows no abre una consola.
pub fn command(program: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}
/// Una ruta tal como la escribe otro programa. Git usa UTF-8 en Windows.
pub fn path(bytes: &[u8]) -> PathBuf {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        PathBuf::from(OsStr::from_bytes(bytes))
    }
    #[cfg(not(unix))]
    {
        // Rebuilding it from its parts turns `/` into `\`.
        Path::new(&*String::from_utf8_lossy(bytes))
            .components()
            .collect()
    }
}
/// Como `Path::canonicalize`, sin el prefijo `\\?\` que Windows añade y otros programas rechazan.
pub fn canonical(path: impl AsRef<Path>) -> io::Result<PathBuf> {
    dunce::canonicalize(path)
}
pub fn home() -> Option<PathBuf> {
    std::env::home_dir().filter(|dir| dir.is_absolute())
}
pub fn config_dir() -> PathBuf {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| home().map(|dir| dir.join(".config")))
    };
    base.expect("No se encontró la carpeta del usuario")
        .join("terminal-gpui")
}
/// Datos que solo sirven en este equipo.
#[cfg(windows)]
pub fn local_dir() -> anyhow::Result<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(|dir| PathBuf::from(dir).join("terminal-gpui"))
        .ok_or_else(|| anyhow::anyhow!("Falta LOCALAPPDATA"))
}
/// Carpeta para los sockets, a la que solo llega este usuario.
pub fn runtime_dir() -> anyhow::Result<PathBuf> {
    #[cfg(windows)]
    return Ok(local_dir()?.join("run"));
    #[cfg(not(windows))]
    {
        // macOS gives each user a private temporary folder instead.
        let name = if cfg!(target_os = "macos") {
            "TMPDIR"
        } else {
            "XDG_RUNTIME_DIR"
        };
        std::env::var_os(name)
            .map(|dir| PathBuf::from(dir).join("terminal-gpui"))
            .ok_or_else(|| anyhow::anyhow!("Falta {name}"))
    }
}
/// Si el proceso sigue abierto.
pub fn alive(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    return Path::new(&format!("/proc/{pid}")).exists();
    #[cfg(not(target_os = "linux"))]
    {
        use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
        let pid = Pid::from_u32(pid);
        // When in doubt, its files are left alone.
        let Ok(mut system) = System::new() else {
            return true;
        };
        system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[pid]),
            true,
            ProcessRefreshKind::nothing(),
        );
        system.process(pid).is_some()
    }
}
pub fn shell() -> String {
    if cfg!(windows) {
        return "powershell.exe".into();
    }
    let default = if cfg!(target_os = "macos") {
        "/bin/zsh"
    } else {
        "/bin/bash"
    };
    std::env::var("SHELL").unwrap_or(default.into())
}
/// La tecla de los atajos de la aplicación: ⌘ en macOS y Ctrl en los demás.
pub fn primary(modifiers: &Modifiers) -> bool {
    if cfg!(target_os = "macos") {
        modifiers.platform
    } else {
        modifiers.control
    }
}
/// La carpeta que se abre cuando no hay ninguna guardada. Un icono del escritorio
/// puede iniciar la aplicación en la raíz o en su propia carpeta de instalación.
pub fn start_folder() -> PathBuf {
    let own = std::env::current_exe().and_then(canonical).ok();
    std::env::current_dir()
        .and_then(canonical)
        .ok()
        .filter(|dir| dir.parent().is_some())
        .filter(|dir| !is_install_dir(dir, own.as_deref()))
        .or_else(home)
        .unwrap_or_else(|| PathBuf::from("/"))
}
fn is_install_dir(dir: &Path, exe: Option<&Path>) -> bool {
    exe.and_then(Path::parent) == Some(dir)
}
/// El programa que abre otra ventana. Dentro de un AppImage es el propio archivo:
/// su contenido desaparece al cerrarse la primera ventana.
pub fn launcher() -> io::Result<PathBuf> {
    match std::env::var_os("APPIMAGE") {
        Some(image) => Ok(image.into()),
        None => std::env::current_exe(),
    }
}
/// Variables de esta aplicación que no deben llegar a los programas de la terminal.
/// `ARGV0`, que pone AppImage, cambia el nombre de todo lo que abre zsh.
pub const PRIVATE: [&str; 5] = ["GDK_BACKEND", "APPIMAGE", "APPDIR", "ARGV0", "OWD"];

/// Un icono del Dock no hereda el PATH de la shell, así que git, gh y los agentes no
/// aparecerían. Debe llamarse antes de crear hilos.
#[cfg(target_os = "macos")]
pub fn import_path() {
    use std::{ffi::OsString, time::Duration};
    // A terminal already gave us the right one.
    if std::env::var_os("TERM").is_some() {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let shell = shell();
    std::thread::spawn(move || {
        let out = Command::new(shell)
            .args(["-l", "-i", "-c", "printf '\\n<PATH>%s</PATH>\\n' \"$PATH\""])
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output();
        let _ = tx.send(out);
    });
    // A slow or broken shell configuration must not keep the window from opening.
    let found = rx
        .recv_timeout(Duration::from_secs(4))
        .ok()
        .and_then(Result::ok)
        .and_then(|out| shell_path(&String::from_utf8_lossy(&out.stdout)));
    let mut path = OsString::from(found.unwrap_or_default());
    if path.is_empty() {
        path = "/opt/homebrew/bin:/usr/local/bin:".into();
        path.push(std::env::var_os("PATH").unwrap_or("/usr/bin:/bin:/usr/sbin:/sbin".into()));
    }
    unsafe { std::env::set_var("PATH", path) }
}
#[cfg(any(target_os = "macos", test))]
fn shell_path(out: &str) -> Option<String> {
    let (_, rest) = out.rsplit_once("<PATH>")?;
    let (path, _) = rest.split_once("</PATH>")?;
    (!path.is_empty()).then(|| path.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_path_among_shell_greetings() {
        let out = "Hola\n\n<PATH>/opt/homebrew/bin:/usr/bin</PATH>\nadiós";
        assert_eq!(shell_path(out).unwrap(), "/opt/homebrew/bin:/usr/bin");
        assert!(shell_path("<PATH></PATH>").is_none());
        assert!(shell_path("nada").is_none());
    }
    #[test]
    fn never_starts_in_the_install_folder() {
        let exe = Path::new("/opt/app/terminal-gpui");
        assert!(is_install_dir(Path::new("/opt/app"), Some(exe)));
        assert!(!is_install_dir(Path::new("/opt"), Some(exe)));
        assert!(!is_install_dir(Path::new("/opt/app"), None));
    }
    #[test]
    fn knows_which_processes_are_alive() {
        assert!(alive(std::process::id()));
        assert!(!alive(u32::MAX - 1));
    }
}
