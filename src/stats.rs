use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use serde::Serialize;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use tauri::State;

const MB: f64 = 1024.0 * 1024.0;

pub struct Stats(Mutex<Option<System>>);

impl Stats {
    pub fn new() -> Self {
        Self(Mutex::new(None))
    }
}

#[derive(Serialize)]
pub struct Snapshot {
    app_mb: f64,
    web_mb: f64,
    cpu: f32,
    processes: usize,
    uptime: u64,
    webview: String,
    os: String,
}

fn family(sys: &System, root: Pid) -> HashSet<Pid> {
    let mut children: HashMap<Pid, Vec<Pid>> = HashMap::new();
    for (pid, process) in sys.processes() {
        if let Some(parent) = process.parent() {
            children.entry(parent).or_default().push(*pid);
        }
    }
    let mut seen = HashSet::from([root]);
    let mut queue = vec![root];
    while let Some(pid) = queue.pop() {
        for child in children.get(&pid).into_iter().flatten() {
            if seen.insert(*child) {
                queue.push(*child);
            }
        }
    }
    seen
}

#[tauri::command]
pub fn menu_stats(state: State<'_, Stats>) -> Option<Snapshot> {
    let me = sysinfo::get_current_pid().ok()?;
    let mut guard = state.0.lock().ok()?;
    if guard.is_none() {
        *guard = System::new().ok();
    }
    let sys = guard.as_mut()?;
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_memory().with_cpu());

    let pids = family(sys, me);
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f32;
    let (mut app, mut web, mut cpu) = (0u64, 0u64, 0f32);
    for pid in &pids {
        let Some(process) = sys.process(*pid) else { continue };
        if *pid == me {
            app += process.memory();
        } else {
            web += process.memory();
        }
        cpu += process.cpu_usage();
    }

    Some(Snapshot {
        app_mb: app as f64 / MB,
        web_mb: web as f64 / MB,
        cpu: cpu / cores,
        processes: pids.len(),
        uptime: sys.process(me).map(|p| p.run_time()).unwrap_or(0),
        webview: tauri::webview_version().unwrap_or_default(),
        os: System::long_os_version().unwrap_or_default(),
    })
}
