use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const RECORD_LIMIT: u64 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Working,
    Waiting,
    Approval,
    Idle,
    Done,
    Failed,
    Interrupted,
    Closed,
}

impl Status {
    pub const COUNT: usize = 8;

    pub fn needs_attention(self) -> bool {
        matches!(self, Self::Waiting | Self::Approval | Self::Failed)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Working => "Working",
            Self::Waiting => "Input",
            Self::Approval => "Approval",
            Self::Idle => "Idle",
            Self::Done => "Done",
            Self::Failed => "Failed",
            Self::Interrupted => "Stopped",
            Self::Closed => "Closed",
        }
    }

    pub fn color(self) -> u32 {
        match self {
            Self::Working => 0x8fdbc2,
            Self::Waiting => 0xffcb83,
            Self::Approval => 0xf3dc80,
            Self::Idle => 0xa4b6ea,
            Self::Done => 0xf0a9c0,
            Self::Failed => 0xff9a90,
            Self::Interrupted => 0xd4b2ea,
            Self::Closed => 0xa8aaa8,
        }
    }

    pub fn zone(self) -> usize {
        match self {
            Self::Working => 0,
            Self::Waiting => 1,
            Self::Idle => 2,
            Self::Done => 3,
            Self::Approval => 4,
            Self::Failed => 5,
            Self::Interrupted => 6,
            Self::Closed => 7,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub status: Status,
    pub detail: String,
    pub updated: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    #[serde(default)]
    pub skin: crate::skins::Skin,
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

// Use only known tool categories. Never put arguments, paths or prompts in activity text.
pub fn tool_activity(name: &str) -> &'static str {
    match name {
        "Read" => "Reading a file",
        "Write" => "Writing a file",
        "Edit" | "MultiEdit" | "NotebookEdit" => "Editing a file",
        "Grep" => "Searching file contents",
        "Glob" => "Finding files",
        "Bash" | "PowerShell" => "Running a command",
        "WebFetch" => "Reading a web page",
        "WebSearch" => "Searching the web",
        "Agent" | "Task" => "Delegating a task",
        "TodoWrite" | "TaskUpdate" | "TaskCreate" => "Updating tasks",
        _ => "Using a tool",
    }
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 96
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub(crate) fn clean(value: &str, limit: usize) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .take(limit)
        .collect()
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub fn data_dir() -> io::Result<PathBuf> {
    if let Some(path) = env::var_os("AGENT_COMMONS_DIR").filter(|p| !p.is_empty()) {
        return Ok(PathBuf::from(path));
    }
    #[cfg(windows)]
    let base = env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let base =
        env::var_os("HOME").map(|path| PathBuf::from(path).join("Library/Application Support"));
    #[cfg(all(unix, not(target_os = "macos")))]
    let base = env::var_os("XDG_STATE_HOME")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|path| PathBuf::from(path).join(".local/state")));
    base.map(|path| path.join("agent-commons"))
        .ok_or_else(|| invalid("Cannot find a state directory. Set AGENT_COMMONS_DIR."))
}

pub fn put(
    dir: &Path,
    id: &str,
    name: &str,
    status: Status,
    detail: &str,
    parent: Option<String>,
) -> io::Result<()> {
    put_event(dir, id, name, status, detail, parent, None)
}

pub fn put_event(
    dir: &Path,
    id: &str,
    name: &str,
    status: Status,
    detail: &str,
    parent: Option<String>,
    session: Option<String>,
) -> io::Result<()> {
    if !valid_id(id) || parent.as_deref().is_some_and(|id| !valid_id(id)) {
        return Err(invalid(
            "Agent IDs must be 1–96 ASCII letters, digits, hyphens or underscores.",
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)?;
    }
    #[cfg(not(unix))]
    fs::create_dir_all(dir)?;
    let name = if name.trim().is_empty() { id } else { name };
    let agent = Agent {
        id: id.to_ascii_lowercase(),
        name: clean(name, 64),
        status,
        detail: clean(detail, 280),
        updated: now(),
        parent,
        session,
        skin: Default::default(),
    };
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(&mut file, &agent)?;
    file.flush()?;
    file.persist(dir.join(format!("{}.json", id.to_ascii_lowercase())))?;
    Ok(())
}

pub fn forget(dir: &Path, id: &str) -> io::Result<()> {
    if !valid_id(id) {
        return Err(invalid("Invalid agent ID"));
    }
    match fs::remove_file(dir.join(format!("{}.json", id.to_ascii_lowercase()))) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

pub fn load(dir: &Path) -> io::Result<Vec<Agent>> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut agents = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json")
            || !entry.file_type().is_ok_and(|kind| kind.is_file())
        {
            continue;
        }
        if let Ok(file) = fs::File::open(path) {
            if let Ok(agent) = serde_json::from_reader::<_, Agent>(file.take(RECORD_LIMIT)) {
                if valid_id(&agent.id) {
                    agents.push(agent);
                }
            }
        }
    }
    agents.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(agents)
}

pub fn demo(count: usize) -> Vec<Agent> {
    let names = [
        "Aki", "Mika", "Ren", "Sora", "Yuki", "Nori", "Hana", "Kenji", "Emi", "Kaito", "Jun",
        "Mei", "Rin", "Nami", "Rei", "Aya",
    ];
    let statuses = [
        Status::Working,
        Status::Waiting,
        Status::Idle,
        Status::Done,
        Status::Working,
        Status::Idle,
        Status::Working,
        Status::Done,
        Status::Waiting,
        Status::Approval,
        Status::Failed,
        Status::Interrupted,
        Status::Closed,
    ];
    (0..count)
        .map(|i| {
            let status = statuses[i % statuses.len()];
            let detail = match status {
                Status::Working => "Running the workspace checks",
                Status::Waiting => "Answer the question in the terminal",
                Status::Approval => "Approve or deny the pending tool",
                Status::Idle => "Ready for the next task",
                Status::Done => "Finished the current task",
                Status::Failed => "Check the terminal output",
                Status::Interrupted => "The turn was stopped",
                Status::Closed => "The terminal session exited",
            };
            let id = format!("demo-{:02}", i + 1);
            let name = if i < names.len() {
                names[i].to_string()
            } else {
                format!("{} {}", names[i % names.len()], i / names.len() + 1)
            };
            Agent {
                id,
                name,
                status,
                detail: detail.into(),
                updated: i as u64,
                parent: None,
                session: None,
                skin: crate::skins::Skin::ALL[i % crate::skins::Skin::ALL.len()],
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concurrent_writes_leave_complete_records() {
        let dir = tempfile::tempdir().unwrap();
        std::thread::scope(|scope| {
            for i in 0..50 {
                let path = dir.path();
                scope.spawn(move || {
                    put(
                        path,
                        &format!("worker-{i}"),
                        "Worker",
                        Status::Working,
                        "",
                        None,
                    )
                    .unwrap()
                });
            }
        });
        assert_eq!(load(dir.path()).unwrap().len(), 50);
        put(
            dir.path(),
            "worker-1",
            "Worker",
            Status::Waiting,
            "Approval",
            None,
        )
        .unwrap();
        assert_eq!(
            load(dir.path())
                .unwrap()
                .iter()
                .find(|agent| agent.id == "worker-1")
                .unwrap()
                .status,
            Status::Waiting
        );
        assert!(put(dir.path(), "../escape", "Invalid", Status::Idle, "", None).is_err());
        forget(dir.path(), "worker-1").unwrap();
        assert_eq!(load(dir.path()).unwrap().len(), 49);
    }
}
