//! CPU y memoria de la aplicación y, por separado, de los agentes abiertos en ella.
use std::{
    collections::{BTreeSet, HashMap},
    time::Instant,
};

#[cfg(target_os = "linux")]
#[path = "usage/linux.rs"]
mod system;
#[cfg(not(target_os = "linux"))]
#[path = "usage/other.rs"]
mod system;
#[cfg(unix)]
pub use system::name;
use system::{Source, TICKS_PER_SECOND};

const APP: &str = "Terminal";
/// Procesos que abre el navegador integrado.
const WEB_ENGINE: [&str; 2] = ["WebKit", "msedgewebview2"];
/// Nombre del proceso y etiqueta de cada agente.
const AGENTS: [(&str, &str); 6] = [
    ("claude", "Claude"),
    ("codex", "Codex"),
    ("hivecode", "HiveCode"),
    ("opencode", "OpenCode"),
    ("kimi", "Kimi"),
    ("agy", "Antigravity"),
];

/// El agente que corresponde al nombre de un programa o de un cliente MCP.
pub fn agent(name: &str) -> Option<&'static str> {
    let name = name.to_lowercase();
    AGENTS
        .iter()
        .find(|(command, label)| name.contains(command) || name.contains(&label.to_lowercase()))
        .map(|(_, label)| *label)
}

#[derive(Clone, Debug)]
pub struct Usage {
    name: &'static str,
    sessions: usize,
    /// Porcentaje de la capacidad total del equipo.
    cpu: f64,
    memory: u64,
}
impl Usage {
    pub fn label(&self) -> String {
        let count = if self.sessions > 1 {
            format!(" ×{}", self.sessions)
        } else {
            String::new()
        };
        format!(
            "{}{count}: CPU {:.0}% · RAM {}",
            self.name,
            self.cpu,
            size(self.memory)
        )
    }
    pub fn is_app(&self) -> bool {
        self.name == APP
    }
}
fn size(bytes: u64) -> String {
    let mb = bytes as f64 / (1 << 20) as f64;
    if mb < 1000. {
        format!("{mb:.0} MB")
    } else {
        format!("{:.1} GB", mb / 1024.)
    }
}

struct Process {
    pid: u32,
    parent: u32,
    name: String,
    ticks: u64,
    start: u64,
}
/// Un agente en marcha; no incluye los que abre otro agente.
#[derive(Clone, Debug, PartialEq)]
pub struct Running {
    pub pid: u32,
    /// Con el PID distingue dos procesos que recibieron el mismo número.
    pub start: u64,
    pub name: &'static str,
    /// PID del primer proceso de su sesión.
    pub session: u32,
}
/// Sesiones abiertas desde la aplicación, por el PID de su primer proceso.
#[derive(Default, PartialEq)]
pub struct Sessions {
    /// Tienen un agente en marcha.
    pub agents: BTreeSet<u32>,
    /// Tienen un agente u otro programa en marcha, y no solo la shell.
    pub busy: BTreeSet<u32>,
    pub running: Vec<Running>,
}
struct Owned {
    process: Process,
    owner: &'static str,
    /// Es el proceso principal y no uno que este abrió.
    main: bool,
}
/// Asigna cada proceso a la aplicación o a un agente. Lo que abre un agente, como sus
/// servidores MCP, cuenta como suyo. Las shells y las otras ventanas se omiten.
fn assign(all: Vec<Process>, own: u32) -> (Vec<Owned>, Sessions) {
    let mut children: HashMap<u32, Vec<Process>> = HashMap::new();
    let mut found = Vec::new();
    let mut sessions = Sessions::default();
    let mut window = String::new();
    for process in all {
        if process.pid == own {
            window = process.name.clone();
            found.push(Owned {
                process,
                owner: APP,
                main: true,
            });
        } else {
            children.entry(process.parent).or_default().push(process);
        }
    }
    let mut pending = vec![(own, None, None)];
    while let Some((parent, inside, session)) = pending.pop() {
        for process in children.remove(&parent).unwrap_or_default() {
            if process.name == window {
                continue;
            }
            let agent = AGENTS
                .iter()
                .find(|(command, _)| *command == process.name)
                .map(|(_, label)| *label);
            if let (None, Some(name)) = (inside, agent) {
                sessions.running.push(Running {
                    pid: process.pid,
                    start: process.start,
                    name,
                    session: session.unwrap_or(process.pid),
                });
            }
            let agent = inside.or(agent);
            if agent.is_some() {
                sessions.agents.insert(session.unwrap_or(process.pid));
            }
            if agent.is_some() || session.is_some() {
                sessions.busy.insert(session.unwrap_or(process.pid));
            }
            pending.push((process.pid, agent, session.or(Some(process.pid))));
            let browser =
                parent == own && WEB_ENGINE.iter().any(|name| process.name.starts_with(name));
            if let Some(owner) = agent.or(browser.then_some(APP)) {
                found.push(Owned {
                    process,
                    owner,
                    main: inside.is_none() && !browser,
                });
            }
        }
    }
    (found, sessions)
}
#[derive(Default)]
pub struct Sampler {
    source: Source,
    last: Option<(Instant, HashMap<(u32, u64), u64>)>,
}
impl Sampler {
    /// La aplicación va primero y después los agentes en uso.
    pub fn sample(&mut self) -> (Vec<Usage>, Sessions) {
        let own = std::process::id();
        let all = self.source.processes();
        let now = Instant::now();
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
        let mut usages: Vec<_> = std::iter::once(APP)
            .chain(AGENTS.map(|(_, label)| label))
            .map(|name| Usage {
                name,
                sessions: 0,
                cpu: 0.,
                memory: 0,
            })
            .collect();
        let mut ticks = HashMap::new();
        let (found, sessions) = assign(all, own);
        for Owned {
            process,
            owner,
            main,
        } in found
        {
            let usage = usages.iter_mut().find(|u| u.name == owner).unwrap();
            usage.sessions += usize::from(main);
            usage.memory += self.source.memory(process.pid);
            let key = (process.pid, process.start);
            if let Some((then, before)) = &self.last {
                // A process missing from the previous sample started after it.
                let used = process
                    .ticks
                    .saturating_sub(before.get(&key).copied().unwrap_or(0));
                let seconds = now.duration_since(*then).as_secs_f64().max(0.001);
                usage.cpu += used as f64 / TICKS_PER_SECOND / seconds / cores * 100.;
            }
            ticks.insert(key, process.ticks);
        }
        self.last = Some((now, ticks));
        usages.retain(|u| u.sessions > 0);
        (usages, sessions)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn separates_the_app_from_each_agent() {
        let process = |pid, parent, name: &str| Process {
            pid,
            parent,
            name: name.into(),
            ticks: 0,
            start: 0,
        };
        let all = vec![
            process(1, 0, "systemd"),
            process(2, 1, "terminal-gpui"),
            process(3, 2, "WebKitWebProces"),
            process(4, 2, "bash"),
            process(5, 4, "claude"),
            process(6, 5, "node"),
            process(7, 6, "codex"),
            process(8, 2, "codex"),
            process(9, 4, "cargo"),
            // Another window opened from this one, and an agent outside of it.
            process(10, 2, "terminal-gpui"),
            process(11, 10, "claude"),
            process(12, 1, "claude"),
            process(13, 2, "bash"),
            process(14, 2, "bash"),
            process(15, 14, "vite"),
        ];
        let (found, sessions) = assign(all, 2);
        assert_eq!(sessions.agents, [4, 8].into());
        assert_eq!(sessions.busy, [4, 8, 14].into());
        let mut running: Vec<_> = sessions
            .running
            .iter()
            .map(|r| (r.pid, r.name, r.session))
            .collect();
        running.sort();
        assert_eq!(running, [(5, "Claude", 4), (8, "Codex", 8)]);
        let mut found: Vec<_> = found
            .iter()
            .map(|o| (o.process.pid, o.owner, o.main))
            .collect();
        found.sort();
        assert_eq!(
            found,
            [
                (2, "Terminal", true),
                (3, "Terminal", false),
                (5, "Claude", true),
                (6, "Claude", false),
                (7, "Claude", false),
                (8, "Codex", true),
            ]
        );
    }
    #[test]
    fn recognizes_agents_by_program_or_client() {
        for (name, label) in [
            ("claude-code", "Claude"),
            ("codex-mcp-client", "Codex"),
            ("agy", "Antigravity"),
            ("Antigravity", "Antigravity"),
        ] {
            assert_eq!(agent(name), Some(label));
        }
        assert_eq!(agent("Shell"), None);
        assert_eq!(agent(""), None);
    }
    #[test]
    fn measures_its_own_work() {
        let mut sampler = Sampler::default();
        sampler.sample();
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(700) {
            std::hint::spin_loop();
        }
        let usage = sampler.sample().0.remove(0);
        assert!(usage.is_app() && usage.memory > 1 << 20);
        assert!(usage.cpu > 0.5 && usage.cpu <= 105., "{usage:?}");
    }
    #[test]
    fn formats_sizes() {
        assert_eq!(size(512 << 20), "512 MB");
        assert_eq!(size(1536 << 20), "1.5 GB");
        let usage = Usage {
            name: "Claude",
            sessions: 2,
            cpu: 3.2,
            memory: 700 << 20,
        };
        assert_eq!(usage.label(), "Claude ×2: CPU 3% · RAM 700 MB");
    }
}
