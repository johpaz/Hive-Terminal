//! El panel Actividad y lo que se anota en él.
use super::*;
use crate::activity::{END, Event, Log, START};
use crate::usage::Running;
use chrono::{DateTime, Local, TimeZone};

/// Filas que se dibujan a la vez.
const ROWS: usize = 300;
const FAILED: u32 = 0xf08080;

pub struct Activity {
    log: Log,
    /// Agente elegido en el filtro.
    filter: Option<String>,
    /// Espera un segundo clic para borrar.
    clearing: bool,
    /// Agentes en marcha, con la sesión en la que se vieron.
    running: BTreeMap<(u32, u64), (&'static str, u32, String)>,
    /// Sesiones cuyo programa informa de sus acciones.
    reporting: BTreeSet<u32>,
}
impl Activity {
    pub fn open(file: PathBuf) -> Self {
        Self {
            log: Log::open(file),
            filter: None,
            clearing: false,
            running: BTreeMap::new(),
            reporting: BTreeSet::new(),
        }
    }
    pub fn opened(&mut self, session: u32, reports: bool) {
        if reports {
            self.reporting.insert(session);
        } else {
            self.reporting.remove(&session);
        }
    }
}
/// Qué hacer para ver las acciones de un agente que no informa de ellas.
/// `opened` son los argumentos del perfil de su sesión y `button`, los de su botón.
fn advice(agent: &str, session: &str, opened: &[String], button: &[String]) -> Option<String> {
    use crate::agent::can_report;
    let program = Path::new(opened.first()?).file_name()?.to_str()?;
    if can_report(opened) {
        Some(format!(
            "{session} se abrió antes de activar el registro. Para ver sus acciones, ciérralo y vuelve a abrirlo con su botón."
        ))
    } else if crate::usage::agent(program).is_none() && can_report(button) {
        Some(format!(
            "{agent} se escribió en {session}. Para ver sus acciones, ciérralo y ábrelo con el botón {agent}."
        ))
    } else {
        None
    }
}
/// Compara los agentes en marcha con los de la muestra anterior.
fn changes<T: Clone>(
    before: &BTreeMap<(u32, u64), T>,
    now: &BTreeMap<(u32, u64), T>,
) -> (Vec<T>, Vec<T>) {
    let missing = |a: &BTreeMap<_, T>, b: &BTreeMap<_, T>| {
        a.iter()
            .filter(|(key, _)| !b.contains_key(*key))
            .map(|(_, value)| value.clone())
            .collect()
    };
    (missing(now, before), missing(before, now))
}
fn action(kind: &str) -> &str {
    match kind {
        START => "Inicio",
        END => "Fin",
        "Bash" | "PowerShell" => "Comando",
        "Read" => "Leer",
        "Write" => "Escribir",
        "Edit" | "MultiEdit" | "NotebookEdit" | "apply_patch" => "Editar",
        "Grep" | "Glob" => "Buscar",
        "WebFetch" => "Leer web",
        "WebSearch" => "Buscar en la web",
        "Agent" | "Task" => "Subagente",
        "browser_open" => "Abrir página",
        "browser_read" => "Leer página",
        "browser_console" => "Ver consola",
        "browser_screenshot" => "Capturar página",
        other => other,
    }
}
fn duration(ms: u64) -> String {
    match ms {
        0..1000 => format!("{ms} ms"),
        1000..60_000 => format!("{} s", ms / 1000),
        _ => format!("{} min", ms / 60_000),
    }
}
fn day(at: &DateTime<Local>, now: &DateTime<Local>) -> String {
    match (now.date_naive() - at.date_naive()).num_days() {
        0 => "Hoy".into(),
        1 => "Ayer".into(),
        _ => at.format("%d/%m/%Y").to_string(),
    }
}
impl Workspace {
    /// Nombre actual de una sesión; vacío si ya no existe.
    fn session_label(&self, id: Option<u32>) -> String {
        id.filter(|id| {
            let profile = self.layout.profiles.get(*id as usize);
            profile.is_some_and(|p| !p.is_empty())
        })
        .map(|id| self.layout.session_name(id))
        .unwrap_or_default()
    }
    pub(super) fn record(&mut self, event: Event, session: Option<u32>, cx: &mut Context<Self>) {
        if !self.layout.activity {
            return;
        }
        let session = self.session_label(session);
        self.write_event(Event { session, ..event });
        cx.notify();
    }
    fn write_event(&mut self, event: Event) {
        if !self.layout.activity {
            return;
        }
        let mut event = event.clipped();
        if action(&event.kind) != "Comando"
            && let Ok(inside) = Path::new(&event.detail).strip_prefix(&self.root)
        {
            event.detail = inside.to_string_lossy().into_owned();
        }
        if let Err(e) = self.activity.log.push(event) {
            self.status = format!("No se pudo guardar la actividad: {e}");
        }
    }
    pub fn receive_events(
        &mut self,
        mut events: futures::channel::mpsc::UnboundedReceiver<crate::agent::Report>,
        cx: &mut Context<Self>,
    ) {
        use futures::StreamExt;
        cx.spawn(async move |this, cx| {
            while let Some((session, event)) = events.next().await {
                if this
                    .update(cx, |s, cx| s.record(event, session, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }
    /// Anota los agentes que empezaron o terminaron desde la muestra anterior.
    pub fn agents_running(&mut self, all: &[Running], cx: &mut Context<Self>) {
        let mut sessions = BTreeMap::new();
        for (&id, term) in &self.terms {
            if let Some(pid) = term.read(cx).pid() {
                sessions.insert(pid, id);
            }
        }
        let now: BTreeMap<_, _> = all
            .iter()
            .filter_map(|agent| {
                let id = *sessions.get(&agent.session)?;
                let label = self.session_label(Some(id));
                Some(((agent.pid, agent.start), (agent.name, id, label)))
            })
            .collect();
        let (started, ended) = changes(&self.activity.running, &now);
        self.activity.running = now;
        for (list, kind) in [(&ended, END), (&started, START)] {
            for (agent, _, session) in list {
                self.write_event(Event {
                    session: session.clone(),
                    ..Event::new(*agent, kind)
                });
            }
        }
        if !started.is_empty() || !ended.is_empty() {
            cx.notify();
        }
    }
    /// La carpeta se cierra y con ella sus agentes.
    pub fn agents_finished(&mut self) {
        for (agent, _, session) in std::mem::take(&mut self.activity.running).into_values() {
            self.write_event(Event {
                session,
                ..Event::new(agent, END)
            });
        }
    }
    fn toggle_activity(&mut self) {
        self.layout.activity = !self.layout.activity;
        self.status = if self.layout.activity {
            "La actividad de los agentes se guarda solo en este equipo"
        } else {
            "La actividad de los agentes ya no se guarda"
        }
        .into();
        self.save_layout();
    }
    /// Avisos de los agentes en marcha que podrían informar y no lo hacen.
    fn silent_agents(&self) -> BTreeSet<String> {
        if self.agent.is_none() {
            return BTreeSet::new();
        }
        let running = self.activity.running.values();
        running
            .filter(|(_, id, _)| !self.activity.reporting.contains(id))
            .filter_map(|(agent, id, session)| {
                let profile = self.layout.profiles.get(*id as usize)?;
                let button = self.agents.get(*agent)?;
                advice(agent, session, self.agents.get(profile)?, button)
            })
            .collect()
    }
    pub(super) fn activity_view(&self, cx: &mut Context<Self>) -> Div {
        let on = self.layout.activity;
        let state = &self.activity;
        let events = &state.log.events;
        let agents: BTreeSet<&str> = events.iter().map(|e| e.agent.as_str()).collect();
        let mut bar = row().id("activity-bar").p_1().overflow_x_scroll().child(
            button(
                "activity-toggle",
                if on { "Registro: sí" } else { "Registro: no" },
                on,
            )
            .on_click(cx.listener(|s, _, _, cx| {
                s.toggle_activity();
                cx.notify();
            })),
        );
        if agents.len() > 1 || state.filter.is_some() {
            let names = agents.iter().map(|a| Some(a.to_string()));
            for name in std::iter::once(None).chain(names) {
                let label = name.clone().unwrap_or("Todos".into());
                let active = state.filter == name;
                bar = bar.child(button(format!("activity-{label}"), label, active).on_click(
                    cx.listener(move |s, _, _, cx| {
                        s.activity.filter = name.clone();
                        cx.notify();
                    }),
                ));
            }
        }
        if !events.is_empty() {
            let sure = state.clearing;
            let label = if sure { "¿Borrar todo?" } else { "Borrar" };
            bar = bar.child(button("activity-clear", label, sure).on_click(cx.listener(
                move |s, _, _, cx| {
                    s.activity.clearing = !sure;
                    if sure {
                        s.activity.filter = None;
                        if let Err(e) = s.activity.log.clear() {
                            s.status = format!("No se pudo borrar la actividad: {e}");
                        }
                    }
                    cx.notify();
                },
            )));
        }
        let mut list = div()
            .id("activity")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px_2();
        if on {
            for notice in self.silent_agents() {
                list = list.child(div().py_2().text_color(rgb(FAILED)).child(notice));
            }
        }
        let now = Local::now();
        let mut last_day = String::new();
        let shown = events
            .iter()
            .rev()
            .filter(|e| state.filter.as_ref().is_none_or(|name| *name == e.agent));
        for event in shown.take(ROWS) {
            let Some(at) = Local.timestamp_millis_opt(event.at_ms).single() else {
                continue;
            };
            let day = day(&at, &now);
            if day != last_day {
                list = list.child(div().pt_2().text_color(rgb(MUTED)).child(day.clone()));
                last_day = day;
            }
            // "Claude 2" already names its agent; "Shell 1" does not.
            let who = if event.session.is_empty() || event.session.starts_with(&event.agent) {
                Some(event.session.clone())
                    .filter(|s| !s.is_empty())
                    .unwrap_or(event.agent.clone())
            } else {
                format!("{} · {}", event.agent, event.session)
            };
            let failed = event.ok == Some(false);
            let mut head = row()
                .flex_wrap()
                .gap_2()
                .child(
                    div()
                        .text_color(rgb(MUTED))
                        .child(at.format("%H:%M:%S").to_string()),
                )
                .child(div().text_color(rgb(MINT)).child(who))
                .child(action(&event.kind).to_owned());
            if failed {
                head = head.child(div().text_color(rgb(FAILED)).child("Falló"));
            }
            if let Some(ms) = event.duration_ms {
                head = head.child(div().text_color(rgb(MUTED)).child(duration(ms)));
            }
            let mut entry = div().py_1().child(head);
            if !event.detail.is_empty() {
                entry = entry.child(
                    div()
                        .w_full()
                        .text_color(rgb(if failed { FAILED } else { MUTED }))
                        .child(event.detail.clone()),
                );
            }
            list = list.child(entry);
        }
        if events.is_empty() {
            list = list.child(div().py_2().text_color(rgb(MUTED)).child(if on {
                "Aún no hay actividad. Lo que hagan los agentes desde ahora aparecerá aquí."
            } else {
                "Activa el registro para guardar qué hace cada agente y cuándo. Queda solo en este equipo."
            }));
        }
        div().size_full().flex().flex_col().child(bar).child(list).child(
            div().p_2().text_color(rgb(MUTED)).child(
                "Claude y Codex, abiertos con su botón, informan de cada acción. Los demás, y los escritos en una shell, solo de su inicio, su fin y el navegador.",
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{advice, changes, day, duration};
    use chrono::{Local, TimeZone};
    use std::collections::BTreeMap;
    #[test]
    fn finds_what_started_and_ended_between_samples() {
        let before = BTreeMap::from([((1, 10), "a"), ((2, 10), "b")]);
        // The system gave the number of a finished process to a new one.
        let now = BTreeMap::from([((1, 10), "a"), ((2, 99), "c")]);
        assert_eq!(changes(&before, &now), (vec!["c"], vec!["b"]));
        assert_eq!(changes(&now, &now), (vec![], vec![]));
    }
    #[test]
    fn tells_how_to_see_the_actions_of_a_silent_agent() {
        let args = |list: &[&str]| list.iter().map(|a| a.to_string()).collect::<Vec<_>>();
        let (shell, claude) = (args(&["/bin/bash"]), args(&["claude"]));
        let typed = advice("Claude", "Shell 1", &shell, &claude).unwrap();
        assert!(typed.starts_with("Claude se escribió en Shell 1"));
        // Opening these again would change nothing.
        let own = args(&["claude", "--settings", "{}"]);
        assert_eq!(advice("Claude", "Mi Claude", &own, &claude), None);
        let kimi = args(&["kimi"]);
        assert_eq!(advice("Kimi", "Kimi 1", &kimi, &kimi), None);
        assert_eq!(advice("Kimi", "Shell 1", &shell, &kimi), None);
        #[cfg(unix)]
        {
            let codex = args(&["codex"]);
            let early = advice("Codex", "Codex 1", &codex, &codex).unwrap();
            assert!(early.starts_with("Codex 1 se abrió antes"));
        }
    }
    #[test]
    fn formats_times() {
        assert_eq!(duration(340), "340 ms");
        assert_eq!(duration(4_900), "4 s");
        assert_eq!(duration(125_000), "2 min");
        let at = |d| Local.with_ymd_and_hms(2026, 3, d, 12, 0, 0).unwrap();
        assert_eq!(day(&at(9), &at(9)), "Hoy");
        assert_eq!(day(&at(8), &at(9)), "Ayer");
        assert_eq!(day(&at(1), &at(9)), "01/03/2026");
    }
}
