use crate::{
    auto_link::{History, Observations},
    console_probe,
    discovery::Discovery,
    model::{self, Agent},
    tab_title::{matches as title_matches, unique},
    warp_tabs::{self, Tab},
    windows_tabs,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    env,
    ffi::c_void,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
    VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};

type Handle = *mut c_void;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
enum Host {
    Warp,
    WindowsTerminal,
    Console,
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Target {
    window: Handle,
    pid: u32,
    host: Host,
}
#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
enum TabLink {
    Warp(String),
    Accessible(Vec<i32>),
    Window,
}
#[derive(Clone, PartialEq, Eq)]
struct Binding {
    target: Target,
    tab: TabLink,
}
#[derive(Deserialize, Serialize)]
struct SavedLink {
    session_pid: u32,
    window: usize,
    window_pid: u32,
    host: Host,
    tab: TabLink,
}

struct Pending {
    id: String,
    deadline: Instant,
    since: SystemTime,
}

#[derive(Default)]
pub struct Terminals {
    linked: HashMap<String, Binding>,
    pending: Option<Pending>,
    automatic: HashSet<String>,
    observed: Observations<Binding>,
    history: History,
    submissions: Vec<(u64, String)>,
    next_sample: Option<Instant>,
    next_inventory: Option<Instant>,
    warp_layout: Option<(PathBuf, SystemTime, Vec<Tab>)>,
    saved: HashMap<String, SavedLink>,
    save_path: Option<PathBuf>,
}

#[repr(C)]
#[derive(Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn EnumWindows(callback: unsafe extern "system" fn(Handle, isize) -> i32, param: isize) -> i32;
    fn GetForegroundWindow() -> Handle;
    fn GetWindowThreadProcessId(window: Handle, pid: *mut u32) -> u32;
    fn IsWindowVisible(window: Handle) -> i32;
    fn GetClassNameW(window: Handle, buffer: *mut u16, size: i32) -> i32;
    fn GetWindowTextW(window: Handle, buffer: *mut u16, size: i32) -> i32;
    fn GetWindowRect(window: Handle, rect: *mut Rect) -> i32;
    fn GetDpiForWindow(window: Handle) -> u32;
    fn IsIconic(window: Handle) -> i32;
    fn ShowWindow(window: Handle, command: i32) -> i32;
    fn SetForegroundWindow(window: Handle) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
    fn QueryFullProcessImageNameW(
        process: Handle,
        flags: u32,
        buffer: *mut u16,
        size: *mut u32,
    ) -> i32;
    fn CloseHandle(handle: Handle) -> i32;
}

impl Terminals {
    pub fn open(dir: &Path) -> Self {
        let path = dir.join("terminal-links");
        let saved = fs::File::open(&path)
            .ok()
            .and_then(|file| serde_json::from_reader(file.take(128 * 1024)).ok())
            .unwrap_or_default();
        Self {
            saved,
            save_path: Some(path),
            ..Self::default()
        }
    }

    fn restore(&mut self, discovered: &Discovery) {
        self.saved.retain(|id, saved| {
            let Some(pid) = discovered.session_pid(id) else {
                return true;
            };
            if pid == saved.session_pid && !self.linked.contains_key(id) {
                let target = Target {
                    window: saved.window as Handle,
                    pid: saved.window_pid,
                    host: saved.host,
                };
                if owned_terminal(target.window) == Some(target) {
                    self.automatic.insert(id.clone());
                    self.linked.insert(
                        id.clone(),
                        Binding {
                            target,
                            tab: saved.tab.clone(),
                        },
                    );
                }
            }
            false
        });
    }

    fn save(&self, discovered: &Discovery) -> Option<()> {
        let path = self.save_path.as_ref()?;
        let mut file = tempfile::NamedTempFile::new_in(path.parent()?).ok()?;
        let mut links: HashMap<&str, &SavedLink> = self
            .saved
            .iter()
            .map(|(id, link)| (id.as_str(), link))
            .collect();
        let current: HashMap<_, _> = self
            .linked
            .iter()
            .filter_map(|(id, binding)| {
                let session_pid = discovered.session_pid(id)?;
                Some((
                    id.as_str(),
                    SavedLink {
                        session_pid,
                        window: binding.target.window as usize,
                        window_pid: binding.target.pid,
                        host: binding.target.host,
                        tab: binding.tab.clone(),
                    },
                ))
            })
            .collect();
        links.extend(current.iter().map(|(&id, link)| (id, link)));
        serde_json::to_writer(file.as_file_mut(), &links).ok()?;
        file.flush().ok()?;
        file.persist(path).ok()?;
        Some(())
    }

    pub fn linked(&self, id: &str) -> bool {
        self.linked.contains_key(id)
    }

    fn match_open_tabs(&mut self, agents: &[Agent]) -> bool {
        let sessions: Vec<_> = agents
            .iter()
            .filter(|a| a.parent.is_none() && a.status != model::Status::Closed)
            .collect();
        if sessions.is_empty() {
            return false;
        }
        let windows = terminals();
        let mut inventory = Vec::new();
        let warp = if windows.iter().any(|w| w.host == Host::Warp) {
            let Some(tabs) = warp_database().and_then(|path| warp_tabs::read(&path)) else {
                return false;
            };
            tabs
        } else {
            Vec::new()
        };
        for &target in &windows {
            match target.host {
                Host::WindowsTerminal => {
                    let Some(tabs) = windows_tabs::inventory(target.window) else {
                        return false;
                    };
                    for (name, id) in tabs {
                        inventory.push((
                            name,
                            Binding {
                                target,
                                tab: TabLink::Accessible(id),
                            },
                        ));
                    }
                }
                Host::Warp => {
                    for tab in warp
                        .iter()
                        .filter(|tab| in_warp_window(tab, target, &warp, &windows))
                    {
                        if !tab.identity.is_empty() {
                            inventory.push((
                                tab.title.clone(),
                                Binding {
                                    target,
                                    tab: TabLink::Warp(tab.identity.clone()),
                                },
                            ));
                        }
                    }
                }
                Host::Console => inventory.push((
                    window_label(target.window, GetWindowTextW),
                    Binding {
                        target,
                        tab: TabLink::Window,
                    },
                )),
            }
        }
        // Expire stale automatic targets so a reopened tab can be learned again.
        self.automatic.retain(|id| {
            let exists = self
                .linked
                .get(id)
                .is_some_and(|binding| inventory.iter().any(|(_, other)| other == binding));
            if !exists {
                self.linked.remove(id);
                self.observed.forget(id);
            }
            exists
        });
        let names: Vec<_> = sessions.iter().map(|a| a.name.as_str()).collect();
        let titles: Vec<_> = inventory.iter().map(|(name, _)| name.as_str()).collect();
        let mut learned = false;
        for (i, j) in crate::tab_title::one_to_one(&names, &titles) {
            let agent = sessions[i];
            let id = agent.session.as_deref().unwrap_or(&agent.id);
            let binding = &inventory[j].1;
            if self.linked.contains_key(id) || self.linked.values().any(|other| other == binding) {
                continue;
            }
            self.linked.insert(id.into(), binding.clone());
            self.automatic.insert(id.into());
            learned = true;
        }
        learned
    }

    pub fn observe(&mut self, discovered: &Discovery, agents: &[Agent]) -> Option<String> {
        let now = Instant::now();
        if self.next_sample.is_some_and(|next| now < next) {
            return None;
        }
        self.next_sample = Some(now + Duration::from_millis(400));
        self.restore(discovered);
        let window = unsafe { GetForegroundWindow() };
        let selected = owned_terminal(window).and_then(|target| self.active_binding(target));
        let selected = selected.filter(|_| unsafe { GetForegroundWindow() } == window);
        let sampled = model::now();
        self.observed.sample(sampled, selected);
        let available = |id: &str| {
            agents.iter().any(|agent| {
                agent.parent.is_none() && agent.session.as_deref().unwrap_or(&agent.id) == id
            })
        };
        self.observed.retain(available);
        self.automatic.retain(|id| {
            if available(id) {
                return true;
            }
            self.linked.remove(id);
            false
        });
        self.submissions
            .extend(self.history.changes(discovered.prompt_history()));
        let now = model::now();
        let mut learned = false;
        if self
            .next_inventory
            .is_none_or(|deadline| Instant::now() >= deadline)
        {
            self.next_inventory = Some(Instant::now() + Duration::from_secs(6));
            learned = self.match_open_tabs(agents);
        }
        self.submissions.sort_unstable();
        self.submissions.dedup();
        for (submitted, id) in std::mem::take(&mut self.submissions) {
            if now.saturating_sub(submitted) > 6000 || submitted > now.saturating_add(1000) {
                continue;
            }
            if submitted > sampled || !available(&id) {
                self.submissions.push((submitted, id));
                continue;
            }
            if self.linked.contains_key(&id) {
                continue;
            }
            let Some(binding) = self.observed.observe(&id, submitted) else {
                continue;
            };
            if self.linked.values().any(|existing| existing == &binding) {
                self.observed.forget(&id);
                continue;
            }
            self.automatic.insert(id.clone());
            self.linked.insert(id, binding);
            learned = true;
        }
        if learned {
            let _ = self.save(discovered);
        }
        learned.then(|| "Claude tab linked automatically.".into())
    }

    fn active_binding(&mut self, target: Target) -> Option<Binding> {
        let tab = match target.host {
            Host::Warp => {
                let path = warp_database()?;
                let revision = snapshot_time(&path)?;
                if self
                    .warp_layout
                    .as_ref()
                    .is_none_or(|(old, saved, _)| old != &path || *saved != revision)
                {
                    self.warp_layout = Some((path.clone(), revision, warp_tabs::read(&path)?));
                }
                let (_, _, tabs) = self.warp_layout.as_ref()?;
                active_warp_tab(target, tabs)?
            }
            Host::WindowsTerminal => TabLink::Accessible(windows_tabs::active_id(target.window)?),
            Host::Console => return None,
        };
        Some(Binding { target, tab })
    }

    pub fn begin_link(&mut self, id: &str) {
        self.pending = Some(Pending {
            id: id.into(),
            deadline: Instant::now() + Duration::from_secs(7),
            since: SystemTime::now(),
        });
    }

    pub fn tick(&mut self) -> Option<String> {
        let pending = self.pending.as_ref()?;
        let now = Instant::now();
        if now < pending.deadline {
            let seconds = pending.deadline.duration_since(now).as_secs() + 1;
            return Some(format!(
                "Switch to the agent's terminal and select its tab ({seconds}s)"
            ));
        }
        let pending = self.pending.take()?;
        let window = unsafe { GetForegroundWindow() };
        let Some(target) = owned_terminal(window) else {
            return Some("No supported terminal selected. Press L to try again.".into());
        };
        let tab = match target.host {
            Host::Warp => warp_database().and_then(|path| {
                if !snapshot_is_new(&path, pending.since) {
                    return None;
                }
                let tabs = warp_tabs::read(&path)?;
                active_warp_tab(target, &tabs)
            }),
            Host::WindowsTerminal => windows_tabs::active_id(window).map(TabLink::Accessible),
            Host::Console => Some(TabLink::Window),
        };
        let Some(tab) = tab else {
            return Some(
                "Couldn't identify the selected tab. Use a unique tab title or try L again.".into(),
            );
        };
        self.automatic.remove(&pending.id);
        self.linked.insert(pending.id, Binding { target, tab });
        Some("Tab linked. Double-click this agent to switch to it.".into())
    }

    pub fn focus(
        &mut self,
        id: &str,
        name: &str,
        discovered: &Discovery,
    ) -> Result<(), &'static str> {
        self.restore(discovered);
        const UNCLEAR: &str = "Tab not identified yet. Leave the dashboard open while you work.";
        let windows = terminals();
        let warp = warp_database().and_then(|path| warp_tabs::read(&path));
        let binding = self
            .linked
            .get(id)
            .filter(|link| matches!(link.tab, TabLink::Warp(_)) || windows.contains(&link.target));
        let resolve = |name, binding| resolve_tab(&windows, warp.as_deref(), name, binding);
        let remembered = || {
            binding.and_then(|link| resolve(name, Some(link)).map(|hit| (hit, Some(link), name)))
        };
        let named = || {
            crate::tab_title::distinctive(name)
                .then(|| resolve(name, None))
                .flatten()
                .map(|hit| (hit, None, name))
        };
        let console;
        let resolved = remembered().or_else(named);
        let ((target, slot), binding, name) = match resolved {
            Some(result) => result,
            None => {
                let probe = discovered
                    .session_pid(id)
                    .and_then(console_probe::read)
                    .ok_or(UNCLEAR)?;
                if let Some(window) = windows.iter().copied().find(|window| {
                    window.host == Host::Console && window.window as usize == probe.window
                }) {
                    return raise(window)
                        .then_some(())
                        .ok_or("Windows kept the terminal in the background.");
                }
                console = probe;
                let title = console.title.trim();
                if !crate::tab_title::distinctive(title) {
                    return Err(UNCLEAR);
                }
                let hit = resolve(title, None).ok_or(UNCLEAR)?;
                (hit, None, title)
            }
        };
        if let Some(slot) = slot {
            if !(1..=8).contains(&slot) {
                return Err(
                    "This Warp tab is outside slots 1-8. Move it into the first eight tabs.",
                );
            }
        }
        if !raise(target) {
            return Err("Windows kept the terminal in the background.");
        }
        match target.host {
            Host::Warp => {
                let slot = slot.ok_or(UNCLEAR)?;
                // Re-read after foregrounding so a reordered or closed tab cannot reuse a stale slot.
                let tabs = warp_database()
                    .and_then(|path| warp_tabs::read(&path))
                    .ok_or(UNCLEAR)?;
                let candidates = terminals();
                let current = unique(tabs.iter().filter(|tab| {
                    in_warp_window(tab, target, &tabs, &candidates)
                        && match binding.map(|binding| &binding.tab) {
                            Some(TabLink::Warp(identity)) => identity == &tab.identity,
                            _ => title_matches(&tab.title, name),
                        }
                }))
                .ok_or(UNCLEAR)?;
                if current.slot != slot {
                    return Err("Warp tabs moved. Double-click the agent again.");
                }
                if !warp_shortcut(target, slot) {
                    return Err("Couldn't send Warp's tab shortcut. Check its tab keybindings.");
                }
            }
            Host::WindowsTerminal => {
                let label = match binding.map(|binding| &binding.tab) {
                    Some(TabLink::Accessible(id)) => windows_tabs::Match::Runtime(id),
                    _ => windows_tabs::Match::Title(name),
                };
                if !windows_tabs::select(target.window, label) {
                    return Err(UNCLEAR);
                }
            }
            Host::Console => {}
        }
        Ok(())
    }
}

fn resolve_tab(
    windows: &[Target],
    warp: Option<&[Tab]>,
    name: &str,
    binding: Option<&Binding>,
) -> Option<(Target, Option<u8>)> {
    let mut found = Vec::new();
    for target in windows.iter().copied().filter(|target| {
        binding.is_none_or(|link| match link.tab {
            TabLink::Warp(_) => target.host == Host::Warp,
            _ => link.target == *target,
        })
    }) {
        match target.host {
            Host::Warp => {
                if let Some(tabs) = warp {
                    for tab in tabs
                        .iter()
                        .filter(|tab| in_warp_window(tab, target, tabs, windows))
                    {
                        let matches = match binding.map(|link| &link.tab) {
                            Some(TabLink::Warp(identity)) => identity == &tab.identity,
                            _ => title_matches(&tab.title, name),
                        };
                        if matches {
                            found.push((target, Some(tab.slot)));
                        }
                    }
                }
            }
            Host::WindowsTerminal => {
                let matcher = match binding.map(|link| &link.tab) {
                    Some(TabLink::Accessible(id)) => windows_tabs::Match::Runtime(id),
                    _ => windows_tabs::Match::Title(name),
                };
                let count = windows_tabs::count(target.window, matcher);
                if count > 1 {
                    return None;
                }
                if count == 1 {
                    found.push((target, None));
                }
            }
            Host::Console => {
                let title = window_label(target.window, GetWindowTextW);
                if binding.is_some() || title_matches(&title, name) {
                    found.push((target, None));
                }
            }
        }
    }
    unique(found.into_iter())
}

fn warp_database() -> Option<PathBuf> {
    let root = PathBuf::from(env::var_os("LOCALAPPDATA")?).join("warp");
    unique(["Warp", "WarpPreview"].into_iter().filter_map(|name| {
        let path = root.join(name).join("data/warp.sqlite");
        path.is_file().then_some(path)
    }))
}

fn snapshot_time(path: &Path) -> Option<SystemTime> {
    [path.to_path_buf(), path.with_extension("sqlite-wal")]
        .iter()
        .filter_map(|file| fs::metadata(file).ok()?.modified().ok())
        .max()
}

fn snapshot_is_new(path: &Path, since: SystemTime) -> bool {
    snapshot_time(path).is_some_and(|modified| modified >= since)
}

fn active_warp_tab(target: Target, tabs: &[Tab]) -> Option<TabLink> {
    let candidates = terminals();
    let tab = unique(
        tabs.iter()
            .filter(|tab| tab.active && in_warp_window(tab, target, tabs, &candidates)),
    )?;
    (!tab.identity.is_empty()).then(|| TabLink::Warp(tab.identity.clone()))
}

fn in_warp_window(tab: &Tab, target: Target, rows: &[Tab], windows: &[Target]) -> bool {
    let database_windows: HashSet<_> = rows.iter().map(|row| row.window).collect();
    let warp_windows: Vec<_> = windows
        .iter()
        .copied()
        .filter(|item| item.host == Host::Warp)
        .collect();
    if database_windows.len() == 1 && warp_windows.len() == 1 {
        return true;
    }
    if tab.bounds[2] <= 0.0 || tab.bounds[3] <= 0.0 {
        return false;
    }
    let close = |window: Target| {
        let mut rect = Rect::default();
        if unsafe { GetWindowRect(window.window, &mut rect) } == 0 {
            return false;
        }
        let values = [
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
        ];
        let dpi = f64::from(unsafe { GetDpiForWindow(window.window) }.max(96)) / 96.0;
        [1.0, dpi].iter().any(|scale| {
            values
                .iter()
                .zip(tab.bounds)
                .all(|(current, saved)| (f64::from(*current) - saved * scale).abs() <= 28.0)
        })
    };
    unique(warp_windows.iter().copied().filter(|window| close(*window))) == Some(target)
        && rows
            .iter()
            .filter(|row| row.slot == 1 && row.window != tab.window)
            .all(|row| {
                row.bounds
                    .iter()
                    .zip(tab.bounds)
                    .any(|(other, value)| (other - value).abs() > 56.0)
            })
}

fn raise(target: Target) -> bool {
    unsafe {
        if IsIconic(target.window) != 0 {
            ShowWindow(target.window, 9);
        }
        SetForegroundWindow(target.window);
        GetForegroundWindow() == target.window
    }
}

fn warp_shortcut(target: Target, slot: u8) -> bool {
    // Only send Warp's documented UI chord to the verified foreground window. No shell text.
    unsafe {
        if GetForegroundWindow() != target.window
            || owned_terminal(target.window) != Some(target)
            || [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN]
                .iter()
                .any(|key| GetAsyncKeyState(i32::from(key.0)) < 0)
        {
            return false;
        }
        let input = |key, up| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: key,
                    dwFlags: if up {
                        KEYEVENTF_KEYUP
                    } else {
                        Default::default()
                    },
                    ..Default::default()
                },
            },
        };
        let digit = VIRTUAL_KEY(u16::from(b'0' + slot));
        let keys = [
            input(VK_CONTROL, false),
            input(digit, false),
            input(digit, true),
            input(VK_CONTROL, true),
        ];
        let sent = SendInput(&keys, std::mem::size_of::<INPUT>() as i32) as usize;
        if sent > 0 && sent < keys.len() {
            let _ = SendInput(&keys[2..], std::mem::size_of::<INPUT>() as i32);
        }
        sent == keys.len()
    }
}

fn window_label(
    window: Handle,
    get: unsafe extern "system" fn(Handle, *mut u16, i32) -> i32,
) -> String {
    let mut buffer = [0_u16; 512];
    let count = unsafe { get(window, buffer.as_mut_ptr(), buffer.len() as i32) };
    String::from_utf16_lossy(&buffer[..count.max(0) as usize])
}

fn owned_terminal(window: Handle) -> Option<Target> {
    let mut pid = 0;
    if window.is_null()
        || unsafe {
            IsWindowVisible(window) == 0 || GetWindowThreadProcessId(window, &mut pid) == 0
        }
    {
        return None;
    }
    let class = window_label(window, GetClassNameW);
    let host = match class.as_str() {
        "ConsoleWindowClass" => Host::Console,
        "CASCADIA_HOSTING_WINDOW_CLASS" => Host::WindowsTerminal,
        _ => {
            let process = unsafe { OpenProcess(0x1000, 0, pid) };
            if process.is_null() {
                return None;
            }
            let mut path = [0_u16; 1024];
            let mut length = path.len() as u32;
            let ok = unsafe {
                let result = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut length);
                CloseHandle(process);
                result != 0
            };
            if !ok {
                return None;
            }
            let path = String::from_utf16_lossy(&path[..length as usize]);
            let name = Path::new(&path).file_name()?.to_str()?.to_ascii_lowercase();
            match name.as_str() {
                "warp.exe" | "warp-terminal.exe" | "warppreview.exe" => Host::Warp,
                "windowsterminal.exe" => Host::WindowsTerminal,
                _ => return None,
            }
        }
    };
    Some(Target { window, pid, host })
}

fn terminals() -> Vec<Target> {
    unsafe extern "system" fn visit(window: Handle, param: isize) -> i32 {
        // EnumWindows completes before the borrowed vector leaves scope.
        let windows = unsafe { &mut *(param as *mut Vec<Target>) };
        if let Some(target) = owned_terminal(window) {
            windows.push(target);
        }
        i32::from(windows.len() < 128)
    }
    let mut windows = Vec::new();
    unsafe { EnumWindows(visit, &mut windows as *mut Vec<Target> as isize) };
    windows
}
