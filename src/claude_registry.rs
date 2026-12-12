use crate::{
    integration::session_key,
    model::{self, Agent, Status},
};
use serde_json::Value;
use std::{collections::HashMap, fs, io::Read, path::Path};

pub struct Session {
    pub agent: Agent,
    #[cfg(windows)]
    pub pid: u32,
}

pub fn sessions(config: &Path) -> HashMap<String, Session> {
    let mut agents = HashMap::new();
    // A WSL or remote mount has its own PID namespace. Watch its transcripts instead.
    if cfg!(windows) && config.to_string_lossy().starts_with(r"\\") {
        return agents;
    }
    let Ok(files) = fs::read_dir(config.join("sessions")) else {
        return agents;
    };
    for entry in files.flatten() {
        if !entry.file_type().is_ok_and(|kind| kind.is_file()) {
            continue;
        }
        let path = entry.path();
        let Some(pid) = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .and_then(|stem| stem.parse::<u32>().ok())
        else {
            continue;
        };
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let Ok(file) = fs::File::open(&path) else {
            continue;
        };
        let Ok(value) = serde_json::from_reader::<_, Value>(file.take(16 * 1024)) else {
            continue;
        };
        let Some(session) = value["sessionId"]
            .as_str()
            .filter(|id| super::discovery::session_id(id))
        else {
            continue;
        };
        let started = value["startedAt"].as_u64().filter(|time| *time > 0);
        if value["pid"].as_u64() != Some(u64::from(pid)) || !live(pid, started) {
            continue;
        }
        let id = session_key(session);
        let folder = value["cwd"]
            .as_str()
            .and_then(|cwd| cwd.rsplit(['/', '\\']).next())
            .unwrap_or("Claude");
        let name = value["name"]
            .as_str()
            .filter(|name| !name.trim().is_empty())
            .map(|name| model::clean(name, 64))
            .unwrap_or_else(|| format!("C {} {}", &session[..6], model::clean(folder, 45)));
        let agent = Agent {
            id: id.clone(),
            name,
            status: Status::Idle,
            detail: "Claude is open in a terminal".into(),
            updated: started.unwrap_or_default(),
            parent: None,
            session: None,
            skin: Default::default(),
        };
        agents.insert(
            id,
            Session {
                agent,
                #[cfg(windows)]
                pid,
            },
        );
    }
    agents
}

#[cfg(target_os = "linux")]
fn live(pid: u32, _: Option<u64>) -> bool {
    pid != 0 && Path::new("/proc").join(pid.to_string()).is_dir()
}

#[cfg(all(unix, not(target_os = "linux")))]
fn live(pid: u32, _: Option<u64>) -> bool {
    unsafe extern "C" {
        fn kill(pid: i32, signal: i32) -> i32;
    }
    // Signal 0 checks existence without sending a signal.
    i32::try_from(pid).is_ok_and(|pid| pid > 0 && unsafe { kill(pid, 0) } == 0)
}

#[cfg(windows)]
fn live(pid: u32, started: Option<u64>) -> bool {
    use std::ffi::c_void;
    type Handle = *mut c_void;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
        fn WaitForSingleObject(process: Handle, milliseconds: u32) -> u32;
        fn GetProcessTimes(
            process: Handle,
            created: *mut [u32; 2],
            exited: *mut [u32; 2],
            kernel: *mut [u32; 2],
            user: *mut [u32; 2],
        ) -> i32;
        fn CloseHandle(handle: Handle) -> i32;
    }
    const SYNCHRONIZE_QUERY: u32 = 0x0010_1000;
    const WAIT_TIMEOUT: u32 = 258;
    const WINDOWS_EPOCH_MS: u64 = 11_644_473_600_000;
    unsafe {
        let process = OpenProcess(SYNCHRONIZE_QUERY, 0, pid);
        if process.is_null() {
            return false;
        }
        let is_live = WaitForSingleObject(process, 0) == WAIT_TIMEOUT;
        let mut created = [0, 0];
        let mut exited = [0, 0];
        let mut kernel = [0, 0];
        let mut user = [0, 0];
        let matches_start = started.is_none_or(|started| {
            if GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user) == 0 {
                return false;
            }
            let ticks = u64::from(created[0]) | (u64::from(created[1]) << 32);
            let created = (ticks / 10_000).saturating_sub(WINDOWS_EPOCH_MS);
            created <= started.saturating_add(1500)
        });
        CloseHandle(process);
        is_live && matches_start
    }
}
