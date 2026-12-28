use super::{AGENTS, Process};
use std::{ffi::OsStr, path::Path};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

/// The accumulated time comes in milliseconds.
pub const TICKS_PER_SECOND: f64 = 1000.;

#[derive(Default)]
pub struct Source(Option<System>);
impl Source {
    pub fn processes(&mut self) -> Vec<Process> {
        if self.0.is_none() {
            self.0 = System::new().ok();
        }
        let Some(system) = &mut self.0 else {
            return Vec::new();
        };
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_cpu()
                .with_memory()
                .with_cmd(UpdateKind::OnlyIfNotSet)
                .without_tasks(),
        );
        system
            .processes()
            .values()
            .map(|p| Process {
                pid: p.pid().as_u32(),
                parent: p.parent().map_or(0, Pid::as_u32),
                name: label(p.name(), p.cmd().first().map(|c| c.as_os_str())),
                ticks: p.accumulated_cpu_time(),
                start: p.start_time(),
            })
            .collect()
    }
    pub fn memory(&self, pid: u32) -> u64 {
        self.0
            .as_ref()
            .and_then(|system| system.process(Pid::from_u32(pid)))
            .map_or(0, |p| p.memory())
    }
}
/// An agent may run from a file named after its version, so the command that the
/// user wrote counts too.
fn label(name: &OsStr, command: Option<&OsStr>) -> String {
    let clean = |name: &OsStr| name.to_string_lossy().trim_end_matches(".exe").to_owned();
    command
        .and_then(|command| Path::new(command).file_name())
        .map(clean)
        .filter(|command| AGENTS.iter().any(|(agent, _)| agent == command))
        .unwrap_or_else(|| clean(name))
}
/// El nombre de un proceso en marcha.
#[cfg(unix)]
pub fn name(pid: u32) -> Option<String> {
    let pid = Pid::from_u32(pid);
    let mut system = System::new().ok()?;
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing(),
    );
    Some(label(system.process(pid)?.name(), None))
}

#[cfg(test)]
mod tests {
    use super::label;
    #[test]
    fn agents_are_known_by_their_command() {
        let name = |name: &str, command: &str| label(name.as_ref(), Some(command.as_ref()));
        assert_eq!(name("2.1.0", "/usr/local/bin/claude"), "claude");
        assert_eq!(name("zsh", "-zsh"), "zsh");
        assert_eq!(label("codex.exe".as_ref(), None), "codex");
    }
}
