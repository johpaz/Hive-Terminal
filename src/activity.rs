//! Historial local de lo que hacen los agentes de una carpeta: qué, quién y cuándo.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::VecDeque,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// Eventos que se conservan en memoria.
const KEPT: usize = 1000;
/// Al superarlo, el archivo pasa a ser el anterior y empieza otro.
const MAX_FILE: u64 = 2 << 20;
const MAX_TEXT: usize = 200;
/// Acciones propias; las demás llevan el nombre de la herramienta.
pub const START: &str = "start";
pub const END: &str = "end";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub at_ms: i64,
    pub agent: String,
    /// Nombre de la sesión al ocurrir; vacío si no se conoce.
    #[serde(default)]
    pub session: String,
    pub kind: String,
    #[serde(default)]
    pub detail: String,
    /// `None` cuando el agente no informa del resultado.
    #[serde(default)]
    pub ok: Option<bool>,
    #[serde(default)]
    pub duration_ms: Option<u64>,
}
impl Event {
    pub fn new(agent: impl Into<String>, kind: impl Into<String>) -> Self {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        Self {
            at_ms: now.as_millis() as i64,
            agent: agent.into(),
            kind: kind.into(),
            ..Default::default()
        }
    }
    /// Una sola línea corta por campo, venga de donde venga.
    pub fn clipped(mut self) -> Self {
        for text in [&mut self.agent, &mut self.kind, &mut self.detail] {
            *text = clip(text);
        }
        self
    }
}
/// La primera línea: las siguientes suelen ser contenido, como en un heredoc.
fn clip(text: &str) -> String {
    let text = text.trim();
    let line = text.lines().next().unwrap_or_default();
    let mut short: String = line.chars().take(MAX_TEXT).collect();
    if short.len() < text.len() {
        short.push('…');
    }
    short
}
/// Una dirección sin usuario, parámetros ni fragmento, donde suele haber claves.
pub fn plain_url(url: &str) -> String {
    let Ok(mut url) = url::Url::parse(url) else {
        return String::new();
    };
    let _ = url.set_username("");
    let _ = url.set_password(None);
    url.set_query(None);
    url.set_fragment(None);
    url.into()
}
/// Resume el aviso de un hook. Solo toma campos conocidos: el resto puede llevar
/// contenido de archivos, prompts o salidas.
pub fn from_hook(agent: &str, hook: &Value) -> Option<Event> {
    let ok = match hook["hook_event_name"].as_str()? {
        // Codex does not say whether a command failed.
        "PostToolUse" => (agent != "Codex").then_some(true),
        "PostToolUseFailure" => Some(false),
        _ => return None,
    };
    let tool = hook["tool_name"].as_str()?;
    // The folder already records these when it serves them.
    if tool.starts_with("mcp__navegador__") {
        return None;
    }
    let input = &hook["tool_input"];
    let field = |name: &str| input[name].as_str().unwrap_or_default().to_owned();
    let mut event = Event::new(agent, tool);
    event.detail = match tool {
        "Bash" | "PowerShell" => field("command"),
        "Read" | "Write" | "Edit" | "MultiEdit" => field("file_path"),
        "NotebookEdit" => field("notebook_path"),
        "Grep" | "Glob" => field("path"),
        "WebFetch" => plain_url(&field("url")),
        "apply_patch" => patched(input),
        _ => String::new(),
    };
    event.ok = ok;
    event.duration_ms = hook["duration_ms"].as_u64();
    Some(event.clipped())
}
/// Los archivos que toca un parche, sin su contenido.
fn patched(input: &Value) -> String {
    let patch = ["command", "input", "patch"]
        .iter()
        .find_map(|name| input[*name].as_str())
        .unwrap_or_default();
    let files: Vec<_> = patch
        .lines()
        .filter_map(|line| {
            ["Update", "Add", "Delete"]
                .iter()
                .find_map(|verb| line.strip_prefix(&format!("*** {verb} File: ")))
        })
        .collect();
    files.join(", ")
}

pub struct Log {
    file: PathBuf,
    pub events: VecDeque<Event>,
}
impl Log {
    pub fn open(file: PathBuf) -> Self {
        let mut events = VecDeque::new();
        for file in [previous(&file), file.clone()] {
            let bytes = fs::read(file).unwrap_or_default();
            for line in bytes.split(|b| *b == b'\n') {
                if let Ok(event) = serde_json::from_slice(line) {
                    keep(&mut events, event);
                }
            }
        }
        Self { file, events }
    }
    pub fn push(&mut self, event: Event) -> io::Result<()> {
        let mut line = serde_json::to_vec(&event)?;
        line.push(b'\n');
        keep(&mut self.events, event);
        if let Some(dir) = self.file.parent() {
            let mut builder = fs::DirBuilder::new();
            #[cfg(unix)]
            std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
            builder.recursive(true).create(dir)?;
        }
        if fs::metadata(&self.file).is_ok_and(|m| m.len() > MAX_FILE) {
            fs::rename(&self.file, previous(&self.file))?;
        }
        let mut options = fs::OpenOptions::new();
        options.append(true).create(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        // A single write, so that two windows never mix their lines.
        options.open(&self.file)?.write_all(&line)
    }
    pub fn clear(&mut self) -> io::Result<()> {
        for file in [previous(&self.file), self.file.clone()] {
            match fs::remove_file(file) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        self.events.clear();
        Ok(())
    }
}
fn previous(file: &Path) -> PathBuf {
    file.with_extension("jsonl.1")
}
fn keep(events: &mut VecDeque<Event>, event: Event) {
    if events.len() == KEPT {
        events.pop_front();
    }
    events.push_back(event);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn hook(tool: &str, input: Value) -> Value {
        json!({"hook_event_name": "PostToolUse", "tool_name": tool, "tool_input": input,
            "tool_response": "SECRETO", "duration_ms": 12})
    }
    #[test]
    fn hooks_keep_the_action_and_drop_the_content() {
        let cases = [
            (
                "Bash",
                json!({"command": "cat > a <<E\nSECRETO\nE"}),
                "cat > a <<E…",
            ),
            (
                "Write",
                json!({"file_path": "/p/a.rs", "content": "SECRETO"}),
                "/p/a.rs",
            ),
            (
                "Edit",
                json!({"file_path": "/p/a.rs", "new_string": "SECRETO"}),
                "/p/a.rs",
            ),
            (
                "WebFetch",
                json!({"url": "https://u:SECRETO@a.dev/x?k=SECRETO#SECRETO", "prompt": "SECRETO"}),
                "https://a.dev/x",
            ),
            (
                "apply_patch",
                json!({"command": "*** Begin Patch\n*** Update File: a.rs\n+SECRETO\n*** Add File: b.rs\n+SECRETO"}),
                "a.rs, b.rs",
            ),
            ("Agent", json!({"prompt": "SECRETO"}), ""),
            ("mcp__otro__enviar", json!({"command": "SECRETO"}), ""),
        ];
        for (tool, input, detail) in cases {
            let event = from_hook("Claude", &hook(tool, input)).unwrap();
            assert_eq!((event.kind.as_str(), event.detail.as_str()), (tool, detail));
            assert_eq!((event.ok, event.duration_ms), (Some(true), Some(12)));
            assert!(!serde_json::to_string(&event).unwrap().contains("SECRETO"));
        }
    }
    #[test]
    fn hooks_tell_failures_and_skip_what_is_already_recorded() {
        let mut call = hook("Bash", json!({"command": "false"}));
        assert_eq!(from_hook("Codex", &call).unwrap().ok, None);
        call["hook_event_name"] = "PostToolUseFailure".into();
        assert_eq!(from_hook("Claude", &call).unwrap().ok, Some(false));
        call["hook_event_name"] = "UserPromptSubmit".into();
        assert!(from_hook("Claude", &call).is_none());
        assert!(from_hook("Claude", &hook("mcp__navegador__browser_open", json!({}))).is_none());
        let long = hook("Bash", json!({"command": "ñ".repeat(500)}));
        let detail = from_hook("Claude", &long).unwrap().detail;
        assert_eq!(detail.chars().count(), MAX_TEXT + 1);
    }
    #[test]
    fn survives_damage_rotation_and_can_be_cleared() {
        let dir = std::env::temp_dir().join(format!("tg-activity-{}", std::process::id()));
        let file = dir.join("a.jsonl");
        let mut log = Log::open(file.clone());
        log.push(Event::new("Claude", START)).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let mut damaged = fs::read(&file).unwrap();
        damaged.extend(b"{\"at_ms\": 1, \xff\n");
        damaged.resize(MAX_FILE as usize + 1, b'\n');
        fs::write(&file, damaged).unwrap();
        log.push(Event::new("Codex", END)).unwrap();
        assert!(previous(&file).exists());
        assert!(fs::metadata(&file).unwrap().len() < 1000);
        let mut again = Log::open(file.clone());
        assert_eq!(again.events, log.events);
        assert_eq!(again.events.len(), 2);
        again.clear().unwrap();
        assert!(!previous(&file).exists() && !file.exists());
        fs::remove_dir(dir).unwrap();
    }
}
