// Attach in a short-lived helper so the dashboard's own console is unaffected.
use serde::{Deserialize, Serialize};
use std::{env, os::windows::process::CommandExt, process::Command};

#[derive(Deserialize, Serialize)]
pub struct Console {
    pub window: usize,
    pub title: String,
}

pub fn read(pid: u32) -> Option<Console> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let current = env::current_exe().ok()?;
    let cli = if current
        .file_stem()?
        .eq_ignore_ascii_case("agent-commons-desktop")
    {
        current.with_file_name("agent-commons.exe")
    } else {
        current
    };
    let output = Command::new(cli)
        .arg("console-probe")
        .arg(pid.to_string())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    output.status.success().then_some(())?;
    serde_json::from_slice(&output.stdout).ok()
}

pub fn report(pid: u32) {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(pid: u32) -> i32;
        fn FreeConsole() -> i32;
        fn GetConsoleWindow() -> usize;
        fn GetConsoleTitleW(buffer: *mut u16, size: u32) -> u32;
    }
    if pid == 0 || pid == u32::MAX || unsafe { AttachConsole(pid) } == 0 {
        return;
    }
    let mut title = [0_u16; 512];
    let window = unsafe { GetConsoleWindow() };
    let len = unsafe { GetConsoleTitleW(title.as_mut_ptr(), title.len() as u32) };
    unsafe { FreeConsole() };
    let title = if (len as usize) < title.len() {
        String::from_utf16_lossy(&title[..len as usize])
    } else {
        String::new()
    };
    let _ = serde_json::to_writer(std::io::stdout().lock(), &Console { window, title });
}
