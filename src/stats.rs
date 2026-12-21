use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use tauri::{AppHandle, Manager, State};

const MB: f64 = 1024.0 * 1024.0;

struct Inner {
    sys: Option<System>,
    #[cfg(windows)]
    gpu: Option<GpuQuery>,
}

pub struct Stats(Arc<Mutex<Inner>>);

impl Stats {
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(Inner {
            sys: None,
            #[cfg(windows)]
            gpu: None,
        })))
    }
}

pub fn release(app: &AppHandle) {
    if let Some(stats) = app.try_state::<Stats>() {
        if let Ok(mut guard) = stats.0.lock() {
            guard.sys = None;
            #[cfg(windows)]
            {
                guard.gpu = None;
            }
        }
    }
}

#[derive(Serialize)]
pub struct Snapshot {
    memory_mb: f64,
    cpu: f32,
    gpu: Option<f32>,
}

fn resident(process: &sysinfo::Process, pid: Pid) -> u64 {
    #[cfg(windows)]
    {
        private_working_set(pid).unwrap_or_else(|| process.memory())
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        process.memory()
    }
}

#[cfg(windows)]
fn private_working_set(pid: Pid) -> Option<u64> {
    use std::mem::{size_of, zeroed};

    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2};
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ};

    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, pid.as_u32());
        if handle.is_null() {
            return None;
        }
        let mut counters: PROCESS_MEMORY_COUNTERS_EX2 = zeroed();
        counters.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
        let ok = K32GetProcessMemoryInfo(handle, &mut counters as *mut _ as *mut PROCESS_MEMORY_COUNTERS, counters.cb);
        CloseHandle(handle);
        (ok != 0).then_some(counters.PrivateWorkingSetSize as u64)
    }
}

#[cfg(windows)]
struct GpuQuery {
    query: windows_sys::Win32::System::Performance::PDH_HQUERY,
    counter: windows_sys::Win32::System::Performance::PDH_HCOUNTER,
    primed: bool,
    buffer: Vec<u8>,
}

#[cfg(windows)]
unsafe impl Send for GpuQuery {}

#[cfg(windows)]
impl GpuQuery {
    fn new() -> Option<Self> {
        use windows_sys::Win32::Foundation::ERROR_SUCCESS;
        use windows_sys::Win32::System::Performance::{PdhAddEnglishCounterW, PdhCollectQueryData, PdhOpenQueryW};

        let path: Vec<u16> = r"\GPU Engine(*)\Utilization Percentage".encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let mut query = std::ptr::null_mut();
            if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != ERROR_SUCCESS {
                return None;
            }
            let mut counter = std::ptr::null_mut();
            if PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) != ERROR_SUCCESS {
                windows_sys::Win32::System::Performance::PdhCloseQuery(query);
                return None;
            }
            let _ = PdhCollectQueryData(query);
            Some(Self { query, counter, primed: false, buffer: Vec::new() })
        }
    }

    fn sample(&mut self, pids: &HashSet<Pid>) -> Option<f32> {
        use windows_sys::Win32::Foundation::ERROR_SUCCESS;
        use windows_sys::Win32::System::Performance::{
            PdhCollectQueryData, PdhGetFormattedCounterArrayW, PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE_ITEM_W,
            PDH_FMT_DOUBLE, PDH_MORE_DATA,
        };

        unsafe {
            if PdhCollectQueryData(self.query) != ERROR_SUCCESS {
                return None;
            }
            if !self.primed {
                self.primed = true;
                return None;
            }

            let mut buffer_size = 0u32;
            let mut item_count = 0u32;
            let status = PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut buffer_size, &mut item_count, std::ptr::null_mut());
            if status != PDH_MORE_DATA || buffer_size == 0 || item_count == 0 {
                return Some(0.0);
            }

            let needed = buffer_size as usize;
            if self.buffer.len() < needed {
                self.buffer.resize(needed, 0);
            }
            let status = PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut buffer_size,
                &mut item_count,
                self.buffer.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W,
            );
            if status != ERROR_SUCCESS {
                return None;
            }

            let items = std::slice::from_raw_parts(self.buffer.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W, item_count as usize);
            let mut by_pid: HashMap<u32, f32> = HashMap::new();
            for item in items {
                if item.FmtValue.CStatus != PDH_CSTATUS_VALID_DATA && item.FmtValue.CStatus != PDH_CSTATUS_NEW_DATA {
                    continue;
                }
                let Some(pid) = instance_pid(item.szName) else { continue };
                if !pids.contains(&Pid::from_u32(pid)) {
                    continue;
                }
                let usage = item.FmtValue.Anonymous.doubleValue as f32;
                by_pid.entry(pid).and_modify(|current| *current = current.max(usage)).or_insert(usage);
            }
            Some(by_pid.values().copied().sum())
        }
    }
}

#[cfg(windows)]
impl Drop for GpuQuery {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::System::Performance::PdhCloseQuery(self.query);
        }
    }
}

#[cfg(windows)]
fn parse_instance_pid(wide: &[u16]) -> Option<u32> {
    const PREFIX: [u16; 4] = [b'p' as u16, b'i' as u16, b'd' as u16, b'_' as u16];
    if !wide.starts_with(&PREFIX) {
        return None;
    }
    let mut pid = 0u32;
    let mut digits = 0usize;
    for &unit in &wide[PREFIX.len()..] {
        if unit == b'_' as u16 {
            break;
        }
        if unit < b'0' as u16 || unit > b'9' as u16 {
            return None;
        }
        pid = pid.checked_mul(10)?.checked_add((unit - b'0' as u16) as u32)?;
        digits += 1;
    }
    (digits > 0).then_some(pid)
}

#[cfg(windows)]
fn instance_pid(name: windows_sys::core::PWSTR) -> Option<u32> {
    if name.is_null() {
        return None;
    }
    let mut len = 0usize;
    unsafe {
        while *name.add(len) != 0 {
            len += 1;
        }
        parse_instance_pid(std::slice::from_raw_parts(name, len))
    }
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

fn sample(inner: &Mutex<Inner>) -> Option<Snapshot> {
    let me = sysinfo::get_current_pid().ok()?;
    let mut guard = inner.lock().ok()?;
    if guard.sys.is_none() {
        guard.sys = System::new().ok();
    }
    #[cfg(windows)]
    if guard.gpu.is_none() {
        guard.gpu = GpuQuery::new();
    }
    let sys = guard.sys.as_mut()?;
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());

    let pids = family(sys, me);
    let pid_list: Vec<Pid> = pids.iter().copied().collect();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&pid_list),
        false,
        ProcessRefreshKind::nothing().with_memory().with_cpu(),
    );

    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f32;
    let (mut memory, mut cpu) = (0u64, 0f32);
    for pid in &pid_list {
        let Some(process) = sys.process(*pid) else { continue };
        memory += resident(process, *pid);
        cpu += process.cpu_usage();
    }

    #[cfg(windows)]
    let gpu = guard.gpu.as_mut().and_then(|query| query.sample(&pids));
    #[cfg(not(windows))]
    let gpu = None;

    Some(Snapshot {
        memory_mb: memory as f64 / MB,
        cpu: cpu / cores,
        gpu,
    })
}

#[tauri::command]
pub async fn menu_stats(state: State<'_, Stats>) -> Result<Option<Snapshot>, ()> {
    let inner = Arc::clone(&state.0);
    Ok(tauri::async_runtime::spawn_blocking(move || sample(&inner)).await.ok().flatten())
}

#[cfg(all(test, windows))]
mod tests {
    use super::{parse_instance_pid, private_working_set};

    #[test]
    fn private_working_set_reports_current_process_memory() {
        let pid = sysinfo::get_current_pid().expect("pid");
        let private = private_working_set(pid).expect("private working set");
        assert!(private > 0);
    }

    #[test]
    fn parses_gpu_instance_pid_without_allocation() {
        let wide: Vec<u16> = "pid_12345_luid_0x00000000_0x00010203_phys_0_eng_0_engtype_3D".encode_utf16().collect();
        assert_eq!(parse_instance_pid(&wide), Some(12345));
        let invalid: Vec<u16> = "other_123".encode_utf16().collect();
        assert_eq!(parse_instance_pid(&invalid), None);
    }
}
