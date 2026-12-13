use crate::model::{self, Status};
use serde_json::{json, Value};
use std::{
    env, fs,
    io::{self, Read, Write},
    path::Path,
    process::{Command, Stdio},
};

#[derive(Clone, Copy, clap::ValueEnum)]
pub enum Provider {
    Claude,
    Codex,
}

pub fn config(provider: Provider) -> Value {
    let mut hooks = serde_json::Map::new();
    for event in [
        "SessionStart",
        "UserPromptSubmit",
        "PreToolUse",
        "PostToolUse",
        "PermissionRequest",
        "Stop",
        "SessionEnd",
        "SubagentStart",
        "SubagentStop",
    ] {
        hooks.insert(
            event.into(),
            json!([{"hooks":[{"type":"command","command":"agent-commons hook"}]}]),
        );
    }
    match provider {
        Provider::Claude => {
            for (event, matcher) in [
                ("PreToolUse", "*"),
                (
                    "Notification",
                    "permission_prompt|idle_prompt|elicitation_dialog|elicitation_url_dialog|elicitation_complete|elicitation_response|agent_needs_input|quota_auto_resume_fired|quota_auto_resume_stale|quota_auto_resume_disabled",
                ),
                ("PermissionDenied", "*"),
                ("PostToolUseFailure", "*"),
                ("StopFailure", "*"),
                ("Interrupt", "*"),
                ("PostCompact", "*"),
            ] {
                hooks.insert(event.into(), json!([{"matcher":matcher,"hooks":[{"type":"command","command":"agent-commons hook"}]}]));
            }
        }
        Provider::Codex => {
            hooks.insert(
                "Interrupt".into(),
                json!([{"hooks":[{"type":"command","command":"agent-commons hook"}]}]),
            );
        }
    }
    json!({"hooks":hooks})
}

/// Install only this app's handler. Existing settings and third-party hooks are preserved.
pub fn setup_claude() -> io::Result<()> {
    let root = env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|path| !path.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| {
            env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
                .map(|home| std::path::PathBuf::from(home).join(".claude"))
        })
        .ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "Claude home directory unavailable")
        })?;
    let exe = env::current_exe()?;
    fs::create_dir_all(&root)?;
    merge_claude_settings(&root.join("settings.json"), &exe)
}

fn merge_claude_settings(path: &Path, exe: &Path) -> io::Result<()> {
    let malformed = || {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "Claude settings have an unsupported structure",
        )
    };
    let mut settings: Value = match fs::File::open(path) {
        Ok(file) => serde_json::from_reader(file.take(2 * 1024 * 1024))?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => json!({}),
        Err(error) => return Err(error),
    };
    let existing = settings
        .as_object_mut()
        .ok_or_else(malformed)?
        .entry("hooks")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or_else(malformed)?;
    let configured = config(Provider::Claude);
    let events = configured["hooks"].as_object().ok_or_else(malformed)?;
    for (event, groups) in events {
        let installed = existing
            .entry(event.clone())
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or_else(malformed)?;
        let mut group = groups[0].clone();
        group["hooks"] = json!([{"type":"command","command":exe,"args":["hook"]}]);
        let mut managed = false;
        for existing_group in installed.iter_mut() {
            let handlers = existing_group["hooks"]
                .as_array_mut()
                .ok_or_else(malformed)?;
            handlers.retain(|handler| {
                let ours = handler == &group["hooks"][0]
                    || (field(handler, "type") == "command"
                        && field(handler, "command") == "agent-commons hook");
                managed |= ours;
                !ours
            });
        }
        if managed {
            installed.retain(|item| {
                item["hooks"]
                    .as_array()
                    .is_some_and(|hooks| !hooks.is_empty())
            });
        }
        installed.push(group);
    }
    let folder = path.parent().ok_or_else(malformed)?;
    let mut staged = tempfile::NamedTempFile::new_in(folder)?;
    serde_json::to_writer_pretty(&mut staged, &settings)?;
    writeln!(staged)?;
    staged.persist(path)?;
    Ok(())
}

fn field<'a>(input: &'a Value, key: &str) -> &'a str {
    input.get(key).and_then(Value::as_str).unwrap_or("")
}

fn shortened_id(prefix: &str, key: &str) -> String {
    let hash = key.bytes().fold(0xcbf29ce484222325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    });
    format!("{prefix}-{hash:016x}")
}

pub(crate) fn session_key(id: &str) -> String {
    shortened_id("session", id)
}

fn publish_hook(dir: &Path, input: &Value, tracked: Option<(&str, &str)>) -> io::Result<()> {
    let event = field(input, "hook_event_name");
    let session = field(input, "session_id");
    if tracked.is_none() && session.is_empty() {
        return Ok(());
    }
    let generated_id = session_key(session);
    let folder = Path::new(field(input, "cwd"))
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Agent session");
    let (id, name) = tracked.unwrap_or((&generated_id, folder));
    let (status, detail) = match event {
        "SessionStart" if matches!(field(input, "source"), "clear" | "compact") => return Ok(()),
        "SessionStart" => (Status::Idle, "Ready for a prompt"),
        "UserPromptSubmit" => (Status::Working, "Responding to a prompt"),
        "PermissionRequest" if field(input, "tool_name") == "AskUserQuestion" => {
            (Status::Waiting, "Answer Claude's question")
        }
        "PermissionRequest" => (Status::Approval, "Approve or deny a pending tool"),
        "Notification" => match field(input, "notification_type") {
            "permission_prompt" => (Status::Approval, "Approve or deny a pending tool"),
            "elicitation_dialog" | "elicitation_url_dialog" | "agent_needs_input" => {
                (Status::Waiting, "Claude needs your input")
            }
            "quota_auto_resume_stale" => (Status::Waiting, "Usage limit reset; continue in Claude"),
            "quota_auto_resume_disabled" => (Status::Interrupted, "Paused at a Claude usage limit"),
            "idle_prompt" => (Status::Idle, "Ready for a prompt"),
            "elicitation_complete" | "elicitation_response" | "quota_auto_resume_fired" => {
                (Status::Working, "Claude resumed work")
            }
            _ => return Ok(()),
        },
        "PreToolUse" if field(input, "tool_name") == "AskUserQuestion" => (
            Status::Waiting,
            "Answer the agent's question in the terminal",
        ),
        "PreToolUse" => (
            Status::Working,
            model::tool_activity(field(input, "tool_name")),
        ),
        "PostToolUse" => (Status::Working, "Processing a tool result"),
        "PostToolUseFailure" => (Status::Working, "Handling a tool failure"),
        "PermissionDenied" => (Status::Working, "Tool permission denied"),
        "Stop" => (Status::Done, "Finished a turn"),
        "StopFailure" => (Status::Failed, "Claude ended the turn with an API error"),
        "SessionEnd" if matches!(field(input, "reason"), "clear" | "logout") => {
            (Status::Closed, "Claude ended this session")
        }
        "SessionEnd" => (Status::Closed, "Session closed"),
        "Interrupt" => (Status::Interrupted, "Turn interrupted"),
        "PostCompact" => (Status::Working, "Claude compacted the context"),
        "SubagentStart" | "SubagentStop" => {
            let child = field(input, "agent_id");
            if child.is_empty() {
                return Ok(());
            }
            let child_id = shortened_id("sub", &format!("{id}/{child}"));
            let kind = field(input, "agent_type");
            let label = if kind.is_empty() { "Subagent" } else { kind };
            let (status, detail) = if event == "SubagentStart" {
                (Status::Working, "Working on a delegated task")
            } else {
                (Status::Done, "Finished a delegated task")
            };
            return model::put(dir, &child_id, label, status, detail, Some(id.into()));
        }
        _ => return Ok(()),
    };
    let alias = (tracked.is_some() && !session.is_empty()).then(|| generated_id.clone());
    model::put_event(dir, id, name, status, detail, None, alias)
}

pub fn hook(dir: &Path) {
    // Always exit successfully and quietly. Monitoring cannot decide an approval or block a turn.
    let mut input = Vec::new();
    if io::stdin()
        .take(2 * 1024 * 1024)
        .read_to_end(&mut input)
        .is_ok()
    {
        if let Ok(event) = serde_json::from_slice::<Value>(&input) {
            let id = env::var("AGENT_COMMONS_ID").ok();
            let name = env::var("AGENT_COMMONS_NAME").ok();
            let tracked = id.as_deref().map(|id| (id, name.as_deref().unwrap_or(id)));
            let _ = publish_hook(dir, &event, tracked);
        }
    }
}

pub fn run(dir: &Path, id: &str, name: &str, command: &[String]) -> io::Result<i32> {
    let Some((program, args)) = command.split_first() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Supply a command after --",
        ));
    };
    let _ = ctrlc::set_handler(|| {});
    model::put(
        dir,
        id,
        name,
        Status::Working,
        "Terminal command started",
        None,
    )?;
    let result = Command::new(program)
        .args(args)
        .env("AGENT_COMMONS_ID", id)
        .env("AGENT_COMMONS_NAME", name)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status();
    let session = model::load(dir)
        .ok()
        .and_then(|rows| rows.into_iter().find(|row| row.id.eq_ignore_ascii_case(id)))
        .and_then(|row| row.session);
    match result {
        Ok(exit) => {
            let code = exit.code().unwrap_or(130);
            let (status, detail) = if exit.success() {
                (Status::Done, "Terminal command finished".into())
            } else {
                (
                    Status::Failed,
                    format!("Terminal command exited with status {code}"),
                )
            };
            if let Err(error) = model::put_event(dir, id, name, status, &detail, None, session) {
                eprintln!("Could not update agent status: {error}");
            }
            Ok(code)
        }
        Err(error) => {
            let _ = model::put_event(
                dir,
                id,
                name,
                Status::Failed,
                "Could not start terminal command",
                None,
                session,
            );
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watches_question_approval_idle_interrupt_and_session_end() {
        let tmp = tempfile::tempdir().unwrap();
        let session = "7c693e89-6166-4f27-904b-e29dd905966a";
        let events = [
            ("PermissionRequest", "", "", Status::Approval),
            ("PreToolUse", "", "AskUserQuestion", Status::Waiting),
            ("Notification", "elicitation_dialog", "", Status::Waiting),
            ("Notification", "elicitation_response", "", Status::Working),
            ("Stop", "", "", Status::Done),
            ("Notification", "idle_prompt", "", Status::Idle),
            ("Interrupt", "", "", Status::Interrupted),
            ("StopFailure", "", "", Status::Failed),
            ("SessionEnd", "", "", Status::Closed),
        ];
        for (event, notification, tool, status) in events {
            publish_hook(
                tmp.path(),
                &json!({
                    "session_id": session, "hook_event_name": event,
                    "notification_type": notification, "tool_name": tool,
                }),
                None,
            )
            .unwrap();
            assert_eq!(model::load(tmp.path()).unwrap()[0].status, status);
        }
    }

    #[test]
    fn setup_preserves_other_hooks_and_is_idempotent() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("settings.json");
        let executable = tmp.path().join("Agent Atrium").join("agent-commons.exe");
        fs::write(&path, br#"{"model":"example","hooks":{"Stop":[{"hooks":[{"type":"command","command":"custom"}]}]}}"#).unwrap();
        merge_claude_settings(&path, &executable).unwrap();
        let first = fs::read(&path).unwrap();
        let settings: Value = serde_json::from_slice(&first).unwrap();
        assert_eq!(settings["model"], "example");
        assert_eq!(
            settings["hooks"]["Stop"][0]["hooks"][0]["command"],
            "custom"
        );
        assert_eq!(settings["hooks"]["Stop"][1]["hooks"][0]["args"][0], "hook");
        merge_claude_settings(&path, &executable).unwrap();
        assert_eq!(fs::read(&path).unwrap(), first);
        fs::write(&path, b"unfinished settings").unwrap();
        assert!(merge_claude_settings(&path, &executable).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"unfinished settings");
    }

    #[test]
    fn hook_tracks_approval_and_delegation_without_recording_prompts() {
        let dir = tempfile::tempdir().unwrap();
        let tracked = Some(("reviewer", "Review agent"));
        for (event, status) in [
            ("SessionStart", Status::Idle),
            ("UserPromptSubmit", Status::Working),
            ("PermissionRequest", Status::Approval),
            ("PostToolUse", Status::Working),
            ("Stop", Status::Done),
        ] {
            publish_hook(
                dir.path(),
                &json!({"hook_event_name":event, "prompt":"private"}),
                tracked,
            )
            .unwrap();
            let records = model::load(dir.path()).unwrap();
            assert_eq!(records[0].status, status);
            assert!(!records[0].detail.contains("private"));
        }
        for (event, status) in [
            ("SubagentStart", Status::Working),
            ("SubagentStop", Status::Done),
        ] {
            publish_hook(
                dir.path(),
                &json!({"hook_event_name":event,"agent_id":"child@123"}),
                tracked,
            )
            .unwrap();
            let records = model::load(dir.path()).unwrap();
            let child = records.iter().find(|a| a.parent.is_some()).unwrap();
            assert_eq!(child.parent.as_deref(), Some("reviewer"));
            assert_eq!(child.status, status);
        }
    }
}
