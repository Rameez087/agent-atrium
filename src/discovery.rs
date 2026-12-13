//! Read recent Claude Code transcripts locally. Transcript text is never put on the board.
use crate::{
    integration::session_key,
    model::{self, Agent, Status},
};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    env, fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const RECENT: Duration = Duration::from_secs(30 * 60);
const QUIET: Duration = Duration::from_secs(120);
const TAIL_BYTES: u64 = 128 * 1024;
const MAX_SESSIONS: usize = 128;
const TITLE_SCAN_BUDGET: u64 = 512 * 1024;

#[derive(Default)]
pub struct Discovery {
    roots: Vec<PathBuf>,
    live: HashMap<String, crate::claude_registry::Session>,
    next_scan: Option<Instant>,
    entries: HashMap<PathBuf, Entry>,
}

struct Entry {
    modified: SystemTime,
    length: u64,
    agent: Option<Agent>,
    title: Option<String>,
    title_cursor: u64,
    activity_end: u64,
}

impl Discovery {
    pub fn local() -> Self {
        let home = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
        let custom = env::var_os("CLAUDE_CONFIG_DIR").filter(|value| !value.is_empty());
        let default = env::var_os(home).map(|value| PathBuf::from(value).join(".claude"));
        let extra = env::var_os("AGENT_COMMONS_CLAUDE_DIRS");
        let mut roots: Vec<_> = custom
            .into_iter()
            .map(PathBuf::from)
            .chain(default)
            .collect();
        if let Some(extra) = &extra {
            roots.extend(env::split_paths(extra).filter(|path| !path.as_os_str().is_empty()));
        }
        for root in &mut roots {
            if root.file_name().is_none_or(|name| name != "projects") {
                root.push("projects");
            }
        }
        roots.sort_unstable();
        roots.dedup();
        Self {
            roots,
            ..Self::default()
        }
    }

    #[cfg(windows)]
    pub fn prompt_history(&self) -> impl Iterator<Item = PathBuf> + '_ {
        self.roots
            .iter()
            .filter_map(|root| root.parent())
            .map(|root| root.join("history.jsonl"))
    }

    #[cfg(windows)]
    pub fn session_pid(&self, key: &str) -> Option<u32> {
        self.live.get(key).map(|session| session.pid)
    }

    pub fn merge(&mut self, mut agents: Vec<Agent>) -> Vec<Agent> {
        let now = Instant::now();
        if self.next_scan.is_none_or(|next| now >= next) {
            self.next_scan = Some(now + Duration::from_secs(2));
            self.scan(SystemTime::now());
        }
        let current = SystemTime::now();
        let mut known: HashMap<String, usize> = agents
            .iter()
            .enumerate()
            .map(|(i, agent)| (agent.session.clone().unwrap_or_else(|| agent.id.clone()), i))
            .collect();
        for entry in self.entries.values() {
            let Some(mut inferred) = entry.agent.clone() else {
                continue;
            };
            if inferred.status == Status::Working
                && current.duration_since(entry.modified).unwrap_or_default() >= QUIET
            {
                inferred.status = Status::Idle;
                inferred.detail = "No recent transcript activity".into();
            }
            if let Some(&i) = known.get(&inferred.id) {
                let direct = &mut agents[i];
                if let Some(title) = &entry.title {
                    direct.name.clone_from(title);
                }
                let pending = matches!(direct.status, Status::Waiting | Status::Approval);
                let answered =
                    inferred.status == Status::Done || inferred.detail == "Claude received input";
                if inferred.updated > direct.updated.saturating_add(2000) && (!pending || answered)
                {
                    direct.status = inferred.status;
                    direct.detail = inferred.detail;
                    direct.updated = inferred.updated;
                }
            } else {
                known.insert(inferred.id.clone(), agents.len());
                if let Some(title) = &entry.title {
                    inferred.name.clone_from(title);
                }
                agents.push(inferred);
            }
        }
        for (id, session) in &self.live {
            if !known.contains_key(id) {
                agents.push(session.agent.clone());
            }
        }
        agents.sort_unstable_by(|a, b| a.id.cmp(&b.id));
        agents
    }

    fn scan(&mut self, now: SystemTime) {
        self.live = self
            .roots
            .iter()
            .filter_map(|root| root.parent())
            .flat_map(crate::claude_registry::sessions)
            .collect();
        let mut candidates = Vec::new();
        for root in &self.roots {
            let Ok(dirs) = fs::read_dir(root) else {
                continue;
            };
            for dir in dirs.flatten() {
                if !dir.file_type().is_ok_and(|kind| kind.is_dir()) {
                    continue;
                }
                let Ok(files) = fs::read_dir(dir.path()) else {
                    continue;
                };
                for file in files.flatten() {
                    let path = file.path();
                    if path.extension().and_then(|ext| ext.to_str()) != Some("jsonl")
                        || !file.file_type().is_ok_and(|kind| kind.is_file())
                    {
                        continue;
                    }
                    let Some(id) = path
                        .file_stem()
                        .and_then(|name| name.to_str())
                        .filter(|id| session_id(id))
                    else {
                        continue;
                    };
                    let Ok(meta) = file.metadata() else {
                        continue;
                    };
                    let Ok(modified) = meta.modified() else {
                        continue;
                    };
                    let key = session_key(id);
                    let active = self.live.contains_key(&key);
                    if active || now.duration_since(modified).unwrap_or_default() < RECENT {
                        candidates.push((active, modified, meta.len(), path, key));
                    }
                }
            }
        }
        candidates.sort_unstable_by(|a, b| b.cmp(a));
        let mut previous = std::mem::take(&mut self.entries);
        let mut title_budget = TITLE_SCAN_BUDGET;
        let mut seen = HashSet::new();
        let mut recent = 0;
        for (active, modified, length, path, key) in candidates {
            if !seen.insert(key) || (!active && recent >= MAX_SESSIONS) {
                continue;
            }
            if !active {
                recent += 1;
            }
            let old = previous.remove(&path);
            let mut entry = match old {
                Some(entry) if (entry.modified, entry.length) == (modified, length) => entry,
                old => read_entry(&path, modified, length, old),
            };
            if entry.title.is_none() && entry.title_cursor > 0 && title_budget > 0 {
                let end = entry.title_cursor;
                let start = end.saturating_sub(TAIL_BYTES.min(title_budget));
                if let Some(bytes) = read_window(&path, start, end) {
                    let (lines, boundary) = complete_start(&bytes, start);
                    let id = path
                        .file_stem()
                        .and_then(|id| id.to_str())
                        .unwrap_or_default();
                    entry.title = lines.rsplit(|byte| *byte == b'\n').find_map(|line| {
                        let marker = b"\"custom-title\"";
                        if !line.windows(marker.len()).any(|window| window == marker) {
                            return None;
                        }
                        let event = serde_json::from_slice(line).ok()?;
                        custom_title(&event, id)
                    });
                    entry.title_cursor = boundary;
                    title_budget -= end - start;
                }
            }
            self.entries.insert(path, entry);
        }
    }
}

pub(crate) fn session_id(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
}

fn read_window(path: &Path, start: u64, end: u64) -> Option<Vec<u8>> {
    let mut file = fs::File::open(path).ok()?;
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::new();
    file.take(end - start).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

fn complete_start(bytes: &[u8], start: u64) -> (&[u8], u64) {
    if start == 0 {
        return (bytes, 0);
    }
    match bytes.iter().position(|byte| *byte == b'\n') {
        Some(newline) => (&bytes[newline + 1..], start + newline as u64 + 1),
        None => (&[], start),
    }
}

fn custom_title(event: &Value, id: &str) -> Option<String> {
    if event["type"] != "custom-title"
        || event["isSidechain"].as_bool() == Some(true)
        || event["sessionId"]
            .as_str()
            .is_some_and(|session| session != id)
    {
        return None;
    }
    let title = model::clean(event["customTitle"].as_str()?.trim(), 64);
    (!title.is_empty()).then_some(title)
}

fn read_entry(path: &Path, modified: SystemTime, length: u64, old: Option<Entry>) -> Entry {
    let start = length.saturating_sub(TAIL_BYTES);
    let old = old.filter(|entry| entry.length <= length);
    let should_search_older = old.as_ref().is_none_or(|entry| start > entry.length);
    let mut entry = Entry {
        modified,
        length,
        agent: old.as_ref().and_then(|entry| entry.agent.clone()),
        title: old.as_ref().and_then(|entry| entry.title.clone()),
        title_cursor: old.as_ref().map_or(start, |entry| entry.title_cursor),
        activity_end: old.as_ref().map_or(0, |entry| entry.activity_end),
    };
    let Some(bytes) = read_window(path, start, length) else {
        return entry;
    };
    let (lines, boundary) = complete_start(&bytes, start);
    if should_search_older {
        entry.title_cursor = boundary;
    }
    let id = path
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let mut cwd = None;
    let mut signal = None;
    let mut offset = boundary;
    for line in lines.split(|byte| *byte == b'\n') {
        offset += line.len() as u64 + 1;
        let Ok(event) = serde_json::from_slice::<Value>(line) else {
            continue;
        };
        if event["isSidechain"].as_bool() == Some(true) {
            continue;
        }
        if let Some(title) = custom_title(&event, id) {
            entry.title = Some(title);
            entry.title_cursor = 0;
        }
        if let Some(dir) = event["cwd"].as_str() {
            cwd = Some(model::clean(
                dir.rsplit(['/', '\\']).next().unwrap_or("Claude"),
                45,
            ));
        }
        if let Some(next) = activity(&event) {
            signal = Some((next, offset.min(length)));
        }
    }
    if let Some(((status, detail), activity_end)) = signal {
        if entry.agent.is_none() || activity_end != entry.activity_end {
            let project = cwd
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| "Claude".into());
            entry.agent = Some(Agent {
                id: session_key(id),
                name: format!("C {} {}", &id[..6], project),
                status,
                detail: detail.into(),
                updated: modified
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as u64,
                parent: None,
                session: None,
                skin: Default::default(),
            });
            entry.activity_end = activity_end;
        }
    }
    entry
}

fn activity(event: &Value) -> Option<(Status, &'static str)> {
    use Status::*;
    match event["type"].as_str()? {
        "system" if event["subtype"] == "turn_duration" => Some((Done, "Finished a turn")),
        "system" if event["subtype"] == "api_error" => {
            Some((Working, "Claude encountered an API error"))
        }
        "user" if event["isMeta"].as_bool() != Some(true) => {
            let content = &event["message"]["content"];
            let actual = content.as_str().is_some_and(|text| !text.is_empty())
                || content.as_array().is_some_and(|blocks| {
                    blocks.iter().any(|block| {
                        matches!(
                            block["type"].as_str(),
                            Some("text" | "image" | "tool_result")
                        )
                    })
                });
            let input = content.as_str().is_some_and(|text| !text.is_empty())
                || content.as_array().is_some_and(|blocks| {
                    blocks
                        .iter()
                        .any(|block| matches!(block["type"].as_str(), Some("text" | "image")))
                });
            if input {
                Some((Working, "Claude received input"))
            } else {
                actual.then_some((Working, "Claude is processing a tool result"))
            }
        }
        "assistant" => {
            let message = &event["message"];
            if message["content"].as_array().is_some_and(|blocks| {
                blocks
                    .iter()
                    .any(|block| block["type"] == "tool_use" && block["name"] == "AskUserQuestion")
            }) {
                return Some((Waiting, "Check the question in the original terminal"));
            }
            if let Some(tool) = message["content"]
                .as_array()
                .and_then(|blocks| blocks.iter().rev().find(|b| b["type"] == "tool_use"))
            {
                return Some((
                    Working,
                    model::tool_activity(tool["name"].as_str().unwrap_or_default()),
                ));
            }
            if matches!(
                message["stop_reason"].as_str(),
                Some("end_turn" | "stop_sequence")
            ) {
                return Some((Done, "Finished a turn"));
            }
            message["content"]
                .as_array()
                .filter(|blocks| !blocks.is_empty())
                .map(|_| (Working, "Claude is responding"))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shows_tool_activity_without_arguments() {
        for (name, expected) in [
            ("Edit", "Editing a file"),
            ("Bash", "Running a command"),
            ("private_name", "Using a tool"),
        ] {
            let event = serde_json::json!({"type":"assistant","message":{"content":[{"type":"tool_use","name":name,"input":{"path":"PRIVATE"}}]}});
            assert_eq!(activity(&event), Some((Status::Working, expected)));
        }
    }
    use super::*;
    use std::io::Write;

    #[test]
    fn combines_two_configuration_roots_and_finds_open_session_before_transcript_exists() {
        let dir = tempfile::tempdir().unwrap();
        let primary = dir.path().join("primary");
        let extra = dir.path().join("extra");
        let id = "00000000-0000-0000-0000-000000000001";
        fs::create_dir_all(primary.join("sessions")).unwrap();
        fs::write(primary.join("sessions").join(format!("{}.json", std::process::id())),
            serde_json::to_vec(&serde_json::json!({"pid":std::process::id(),"sessionId":id,"name":"Open in Windows Terminal","startedAt":model::now()})).unwrap()).unwrap();
        fs::create_dir_all(extra.join("projects/project")).unwrap();
        fs::write(
            extra.join("projects/project/00000000-0000-0000-0000-000000000002.jsonl"),
            br#"{"type":"user","message":{"content":"work"}}"#,
        )
        .unwrap();
        let mut discovery = Discovery {
            roots: vec![primary.join("projects"), extra.join("projects")],
            ..Default::default()
        };
        let agents = discovery.merge(Vec::new());
        assert_eq!(agents.len(), 2);
        assert!(agents
            .iter()
            .any(|agent| agent.id == session_key(id) && agent.status == Status::Idle));
    }

    #[test]
    fn custom_title_is_found_beyond_the_activity_tail_and_refreshes_live() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("project");
        fs::create_dir(&project).unwrap();
        let path = project.join("aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa.jsonl");
        let mut file = fs::File::create(&path).unwrap();
        writeln!(
            file,
            r#"{{"type":"custom-title","customTitle":"Original release review"}}"#
        )
        .unwrap();
        for _ in 0..12 {
            writeln!(
                file,
                r#"{{"type":"progress","data":"{}"}}"#,
                "x".repeat(16000)
            )
            .unwrap();
        }
        writeln!(file, r#"{{"type":"user","message":{{"content":"test"}}}}"#).unwrap();
        // Windows can defer publishing the last-write time until the writer closes.
        drop(file);
        let mut discovery = Discovery {
            roots: vec![dir.path().into()],
            ..Default::default()
        };
        let old = discovery.merge(Vec::new()).pop().unwrap();
        assert_eq!(old.name, "Original release review");
        let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
        writeln!(
            file,
            r#"{{"type":"custom-title","customTitle":"Review Android rollout"}}"#
        )
        .unwrap();
        drop(file);
        discovery.next_scan = None;
        let mut direct = old.clone();
        direct.status = Status::Waiting;
        let renamed = discovery.merge(vec![direct]).pop().unwrap();
        assert_eq!(renamed.name, "Review Android rollout");
        assert_eq!(renamed.status, Status::Waiting);
        assert_eq!(renamed.updated, old.updated);
    }

    #[test]
    fn finds_existing_same_project_sessions_and_updates_them_without_hooks() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("D--Pockettogether-work");
        fs::create_dir(&project).unwrap();
        let first = project.join("aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa.jsonl");
        let second = project.join("bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb.jsonl");
        let prompt = br#"{"type":"user","cwd":"D:\\Pockettogether-work","message":{"content":"PRIVATE_PROMPT"}}"#;
        for path in [&first, &second] {
            fs::File::create(path)
                .unwrap()
                .write_all(&[&prompt[..], b"\n"].concat())
                .unwrap();
        }
        let mut d = Discovery {
            roots: vec![dir.path().into()],
            ..Default::default()
        };
        let agents = d.merge(Vec::new());
        assert_eq!(agents.len(), 2);
        assert_ne!(agents[0].name, agents[1].name);
        assert!(agents
            .iter()
            .all(|a| a.status == Status::Working && !a.detail.contains("PRIVATE")));
        let append = |line: &[u8]| {
            fs::OpenOptions::new()
                .append(true)
                .open(&first)
                .unwrap()
                .write_all(line)
                .unwrap()
        };
        append(b"{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"tool_use\",\"name\":\"AskUserQuestion\"}]}}\n{\"type\":");
        d.next_scan = None;
        let agents = d.merge(Vec::new());
        let first_id = session_key(first.file_stem().unwrap().to_str().unwrap());
        let first = agents.iter().find(|row| row.id == first_id).unwrap();
        assert_eq!(first.status, Status::Waiting);
        let mut direct = first.clone();
        direct.id = "named-review".into();
        direct.session = Some(first_id.clone());
        direct.detail = "Exact hook state".into();
        let merged = d.merge(vec![direct]);
        assert_eq!(merged.len(), 2);
        assert_eq!(
            merged
                .iter()
                .find(|row| row.id == "named-review")
                .unwrap()
                .detail,
            "Exact hook state"
        );
        append(b"\"system\",\"subtype\":\"turn_duration\"}\n");
        d.next_scan = None;
        let agents = d.merge(Vec::new());
        assert_eq!(
            agents.iter().find(|row| row.id == first_id).unwrap().status,
            Status::Done
        );
    }
}
