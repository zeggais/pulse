use std::collections::HashMap;
use std::ffi::CStr;
use std::mem::{size_of_val, zeroed};
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use sysinfo::{Networks, System};

#[derive(Debug, Default, Clone)]
pub struct Sample {
    pub cpu: f32,
    pub cores: Vec<f32>,
    pub used: u64,
    pub total: u64,
    pub swap_used: u64,
    pub swap_total: u64,
    pub download: f64,
    pub upload: f64,
    pub interfaces: Vec<Interface>,
    pub disk_free: u64,
    pub disk_total: u64,
    pub read: f64,
    pub write: f64,
    pub processes: Vec<Proc>,
    pub uptime: u64,
    pub chip: String,
    pub os: String,
}

#[derive(Debug, Default, Clone)]
pub struct Interface {
    pub name: String,
    pub download: f64,
    pub upload: f64,
    pub received: u64,
    pub sent: u64,
}

#[derive(Debug, Default, Clone)]
pub struct Proc {
    pub pid: u32,
    pub parent: u32,
    pub name: String,
    pub path: String,
    pub user: String,
    pub cpu: f32,
    pub ram: u64,
    pub read: f64,
    pub write: f64,
    pub age: u64,
    pub measured: bool,
    pub rss: bool,
}

pub struct Collector {
    system: System,
    networks: Networks,
    users: HashMap<u32, String>,
    previous: HashMap<u32, libc::rusage_info_v2>,
    last: Instant,
    tick_seconds: f64,
    os: String,
}

impl Collector {
    pub fn new() -> Self {
        Self {
            system: System::new(),
            networks: Networks::new(),
            users: HashMap::new(),
            previous: HashMap::new(),
            last: Instant::now(),
            tick_seconds: tick_seconds(),
            os: System::os_version().map_or_else(|| "macOS".into(), |v| format!("macOS {v}")),
        }
    }

    pub fn sample(&mut self) -> Sample {
        let now = Instant::now();
        let seconds = (now - self.last).as_secs_f64().max(0.001);
        self.last = now;
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.networks.refresh(true);
        let mut interfaces: Vec<_> = self
            .networks
            .iter()
            .filter(|(name, n)| {
                !name.starts_with("lo") && (n.total_received() > 0 || n.total_transmitted() > 0)
            })
            .map(|(name, n)| Interface {
                name: name.clone(),
                download: n.received() as f64 / seconds,
                upload: n.transmitted() as f64 / seconds,
                received: n.total_received(),
                sent: n.total_transmitted(),
            })
            .collect();
        interfaces.sort_by(|a, b| {
            (b.download + b.upload)
                .total_cmp(&(a.download + a.upload))
                .then_with(|| (b.sent + b.received).cmp(&(a.sent + a.received)))
                .then_with(|| a.name.cmp(&b.name))
        });

        let (download, upload) = network_rates(&interfaces);
        let (disk_free, disk_total) = disk_space();
        let processes = self.processes(seconds);
        let s = &self.system;
        Sample {
            cpu: s.global_cpu_usage(),
            cores: s.cpus().iter().map(|cpu| cpu.cpu_usage()).collect(),
            used: s.used_memory(),
            total: s.total_memory(),
            swap_used: s.used_swap(),
            swap_total: s.total_swap(),
            download,
            upload,
            interfaces,
            disk_free,
            disk_total,
            read: processes.iter().map(|p| p.read).sum(),
            write: processes.iter().map(|p| p.write).sum(),
            processes,
            uptime: System::uptime(),
            chip: s
                .cpus()
                .first()
                .map(|c| c.brand().trim().to_owned())
                .unwrap_or_default(),
            os: self.os.clone(),
        }
    }

    fn processes(&mut self, seconds: f64) -> Vec<Proc> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let mut current = HashMap::with_capacity(self.previous.len());
        let ids = pids();
        let mut processes = Vec::with_capacity(ids.len());
        for pid in ids {
            let Some(mut p) = describe(pid, now, &mut self.users) else {
                continue;
            };
            if let Some(usage) = usage(pid) {
                p.measured = true;
                p.ram = usage.ri_phys_footprint;
                // macOS can reuse a PID after a process exits.
                if let Some(old) = self.previous.get(&p.pid)
                    && usage.ri_proc_start_abstime == old.ri_proc_start_abstime
                {
                    let ticks = usage.ri_user_time.saturating_sub(old.ri_user_time)
                        + usage.ri_system_time.saturating_sub(old.ri_system_time);
                    p.cpu = (100. * ticks as f64 * self.tick_seconds / seconds) as f32;
                    p.read = usage
                        .ri_diskio_bytesread
                        .saturating_sub(old.ri_diskio_bytesread)
                        as f64
                        / seconds;
                    p.write = usage
                        .ri_diskio_byteswritten
                        .saturating_sub(old.ri_diskio_byteswritten)
                        as f64
                        / seconds;
                }
                current.insert(p.pid, usage);
            }
            processes.push(p);
        }
        self.previous = current;
        fill_protected(&mut processes);
        processes
    }
}

fn network_rates(interfaces: &[Interface]) -> (f64, f64) {
    // The physical interface already counts packets sent through a VPN tunnel.
    interfaces
        .iter()
        .filter(|n| n.name.starts_with("en") || n.name.starts_with("pdp_ip"))
        .fold((0., 0.), |(d, u), n| (d + n.download, u + n.upload))
}

fn disk_space() -> (u64, u64) {
    // SAFETY: statfs reads a NUL-terminated path and writes to the supplied struct.
    unsafe {
        let mut fs = zeroed();
        if libc::statfs(c"/System/Volumes/Data".as_ptr(), &mut fs) != 0 {
            return (0, 0);
        }
        let block = u64::from(fs.f_bsize);
        (fs.f_bavail * block, fs.f_blocks * block)
    }
}

#[allow(deprecated)]
fn tick_seconds() -> f64 {
    // SAFETY: mach_timebase_info fills both integer fields on success.
    unsafe {
        let mut info = zeroed();
        if libc::mach_timebase_info(&mut info) == 0 && info.denom != 0 {
            f64::from(info.numer) / f64::from(info.denom) * 1e-9
        } else {
            1e-9
        }
    }
}

fn pids() -> Vec<i32> {
    // SAFETY: The first call requests a count. The second gets the buffer size in bytes.
    unsafe {
        let count = libc::proc_listallpids(std::ptr::null_mut(), 0).max(0) as usize;
        let mut ids = vec![0i32; count + 64];
        let n = libc::proc_listallpids(ids.as_mut_ptr().cast(), size_of_val(ids.as_slice()) as i32);
        ids.truncate(n.max(0) as usize);
        ids
    }
}

fn usage(pid: i32) -> Option<libc::rusage_info_v2> {
    // SAFETY: The output struct matches RUSAGE_INFO_V2.
    unsafe {
        let mut info: libc::rusage_info_v2 = zeroed();
        (libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V2, &raw mut info as _) == 0).then_some(info)
    }
}

fn describe(pid: i32, now: u64, users: &mut HashMap<u32, String>) -> Option<Proc> {
    // SAFETY: Each call receives an initialized buffer of the specified size.
    unsafe {
        let mut info: libc::proc_bsdinfo = zeroed();
        let (parent, uid, comm, age) = if libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            0,
            &raw mut info as _,
            size_of_val(&info) as i32,
        ) == size_of_val(&info) as i32
        {
            (
                info.pbi_ppid,
                info.pbi_uid,
                info.pbi_comm,
                now.saturating_sub(info.pbi_start_tvsec),
            )
        } else {
            let mut short: libc::proc_bsdshortinfo = zeroed();
            if libc::proc_pidinfo(
                pid,
                libc::PROC_PIDT_SHORTBSDINFO,
                0,
                &raw mut short as _,
                size_of_val(&short) as i32,
            ) != size_of_val(&short) as i32
            {
                return None;
            }
            (short.pbsi_ppid, short.pbsi_uid, short.pbsi_comm, 0)
        };
        let mut buf = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
        let n = libc::proc_pidpath(pid, buf.as_mut_ptr().cast(), buf.len() as u32);
        let path = String::from_utf8_lossy(&buf[..n.max(0) as usize]).into_owned();
        let name = if path.is_empty() {
            let bytes = comm.map(|c| c as u8);
            String::from_utf8_lossy(bytes.split(|c| *c == 0).next().unwrap_or_default())
                .into_owned()
        } else {
            path.rsplit('/').next().unwrap_or(&path).to_owned()
        };
        Some(Proc {
            pid: pid as u32,
            parent,
            name,
            path,
            user: users.entry(uid).or_insert_with(|| user_name(uid)).clone(),
            age,
            ..Proc::default()
        })
    }
}

fn user_name(uid: u32) -> String {
    // SAFETY: We copy pw_name before the getpwuid_r buffer goes out of scope.
    unsafe {
        let mut pwd = zeroed();
        let mut result = std::ptr::null_mut();
        let mut buf = [0; 4096];
        if libc::getpwuid_r(uid, &mut pwd, buf.as_mut_ptr(), buf.len(), &mut result) == 0
            && !result.is_null()
            && !pwd.pw_name.is_null()
        {
            CStr::from_ptr(pwd.pw_name).to_string_lossy().into_owned()
        } else {
            uid.to_string()
        }
    }
}

// For services owned by other users, ps can report resident memory and
// average CPU usage. Per-process I/O rates remain unavailable.
fn fill_protected(processes: &mut [Proc]) {
    let mut missing: HashMap<_, _> = processes
        .iter_mut()
        .filter(|p| !p.measured)
        .map(|p| (p.pid, p))
        .collect();
    if missing.is_empty() {
        return;
    }
    let Ok(out) = Command::new("/bin/ps")
        .env("LC_ALL", "C")
        .args(["-axo", "pid=,rss=,%cpu=,etime="])
        .output()
    else {
        return;
    };
    apply_ps_output(&mut missing, &String::from_utf8_lossy(&out.stdout));
}

fn apply_ps_output(missing: &mut HashMap<u32, &mut Proc>, output: &str) {
    for line in output.lines() {
        let mut fields = line.split_ascii_whitespace();
        if let (Some(pid), Some(rss), Some(cpu), Some(age)) = (
            fields.next().and_then(|v| v.parse::<u32>().ok()),
            fields.next().and_then(|v| v.parse::<u64>().ok()),
            fields.next().and_then(|v| v.parse::<f32>().ok()),
            fields.next(),
        ) && let Some(p) = missing.get_mut(&pid)
        {
            p.ram = rss * 1024;
            p.cpu = cpu;
            p.age = elapsed(age).unwrap_or_default();
            p.measured = true;
            p.rss = true;
        }
    }
}

fn elapsed(value: &str) -> Option<u64> {
    let (days, clock) = match value.split_once('-') {
        Some((d, c)) => (d.parse::<u64>().ok()?, c),
        None => (0, value),
    };
    clock
        .split(':')
        .try_fold(0, |acc, part| Some(acc * 60 + part.parse::<u64>().ok()?))
        .map(|t| t + 86400 * days)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_totals_include_cellular_and_exclude_vpn_tunnels() {
        let interfaces = [("en0", 40., 5.), ("pdp_ip0", 10., 3.), ("utun3", 35., 4.)].map(
            |(name, download, upload)| Interface {
                name: name.into(),
                download,
                upload,
                ..Default::default()
            },
        );
        assert_eq!(network_rates(&interfaces), (50., 8.));
        assert_eq!(network_rates(&interfaces[2..]), (0., 0.));
    }

    #[test]
    fn ps_fallback_converts_rss_to_bytes_and_skips_invalid_rows() {
        let mut service = Proc::default();
        let mut unreadable = Proc::default();
        let mut missing = HashMap::from([(42, &mut service), (58, &mut unreadable)]);
        apply_ps_output(
            &mut missing,
            "58  -  0.0  00:01\n   42   8192  1.5  02:10\n",
        );
        assert_eq!(service.ram, 8192 * 1024);
        assert_eq!(service.cpu, 1.5);
        assert_eq!(service.age, 130);
        assert!(service.rss && service.measured);
        assert!(!unreadable.measured);
    }

    #[test]
    fn ps_elapsed_time() {
        assert_eq!(elapsed("00:42"), Some(42));
        assert_eq!(elapsed("02:01:03"), Some(7263));
        assert_eq!(elapsed("01-23:59:59"), Some(172799));
        assert_eq!(elapsed(""), None);
    }

    #[test]
    fn live_sample() {
        let mut collector = Collector::new();
        let initial = collector.sample();
        assert_eq!((initial.read, initial.write), (0., 0.));
        std::thread::sleep(
            sysinfo::MINIMUM_CPU_UPDATE_INTERVAL + std::time::Duration::from_millis(50),
        );
        let s = collector.sample();
        assert!(s.total > 0 && s.used <= s.total);
        assert!(s.disk_total > 0 && s.disk_free <= s.disk_total);
        assert!(!s.cores.is_empty() && (0.0..=100.0).contains(&s.cpu));
        assert!(s.cores.iter().all(|v| (0.0..=100.0).contains(v)));
        let p = s
            .processes
            .iter()
            .find(|p| p.pid == std::process::id())
            .unwrap();
        assert!(p.measured && !p.rss && p.ram > 0 && p.cpu.is_finite());
        assert!(!p.path.is_empty() && !p.name.is_empty() && !p.user.is_empty());
    }
}
