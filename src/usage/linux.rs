use super::Process;
use std::fs;

// USER_HZ is fixed at 100 on every Linux architecture this app supports.
pub const TICKS_PER_SECOND: f64 = 100.;

#[derive(Default)]
pub struct Source;
impl Source {
    pub fn processes(&mut self) -> Vec<Process> {
        fs::read_dir("/proc")
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_name().as_encoded_bytes()[0].is_ascii_digit())
            .filter_map(|e| parse(&fs::read_to_string(e.path().join("stat")).ok()?))
            .collect()
    }
    /// PSS reparte la memoria compartida para no contarla una vez por proceso.
    pub fn memory(&self, pid: u32) -> u64 {
        let field = |file: &str, key: &str| -> Option<u64> {
            fs::read_to_string(format!("/proc/{pid}/{file}"))
                .ok()?
                .lines()
                .find_map(|line| line.strip_prefix(key))?
                .split_whitespace()
                .next()?
                .parse()
                .ok()
        };
        field("smaps_rollup", "Pss:")
            .or_else(|| field("status", "VmRSS:"))
            .unwrap_or(0)
            * 1024
    }
}
/// El nombre de un proceso en marcha.
pub fn name(pid: u32) -> Option<String> {
    let name = fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
    Some(name.trim().to_owned())
}
fn parse(stat: &str) -> Option<Process> {
    // The name may contain spaces and parentheses, so split at the last one.
    let (head, tail) = stat.rsplit_once(')')?;
    let (pid, name) = head.split_once('(')?;
    let fields: Vec<_> = tail.split_whitespace().collect();
    let number = |i: usize| fields.get(i)?.parse::<u64>().ok();
    Some(Process {
        pid: pid.trim().parse().ok()?,
        name: name.to_owned(),
        parent: number(1)? as u32,
        ticks: number(11)? + number(12)?,
        start: number(19)?,
    })
}

#[cfg(test)]
mod tests {
    use super::parse;
    #[test]
    fn parses_names_with_parentheses() {
        let p = parse("42 (a (b) c) S 7 1 1 0 -1 0 0 0 0 0 30 12 0 0 20 0 1 0 999 0").unwrap();
        assert_eq!((p.pid, p.parent, p.ticks, p.start), (42, 7, 42, 999));
        assert_eq!(p.name, "a (b) c");
        assert!(parse("").is_none());
    }
}
