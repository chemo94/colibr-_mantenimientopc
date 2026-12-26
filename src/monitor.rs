//! Lectura continua del estado del equipo y cálculo de la nota de salud.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use sysinfo::{Disks, Networks, ProcessesToUpdate, System};

#[derive(Clone, Default)]
pub struct Disk {
    pub name: String,
    pub free: u64,
    pub total: u64,
    pub removable: bool,
}
#[derive(Clone, Default)]
pub struct Proc {
    pub pid: u32,
    pub name: String,
    pub cpu: f32,
    pub mem: u64,
    pub path: String,
}
#[derive(Clone, Default)]
pub struct Snap {
    pub ready: bool,
    pub cpu: f32,
    pub mem_used: u64,
    pub mem_total: u64,
    pub disks: Vec<Disk>,
    pub down: u64,
    pub up: u64,
    pub uptime: u64,
    pub procs: Vec<Proc>,
    pub cpu_name: String,
    pub os: String,
    pub startup: usize,
    pub defender: Option<bool>,
}
#[derive(Default)]
pub struct Monitor {
    pub snap: Mutex<Snap>,
    pub hist: Mutex<Vec<f32>>,
    pub want_procs: AtomicBool,
    pub new_usb: Mutex<Vec<String>>,
}
impl Monitor {
    pub fn start() -> Arc<Monitor> {
        let m = Arc::new(Monitor::default());
        let me = m.clone();
        std::thread::spawn(move || me.run());
        m
    }
    fn run(&self) {
        let mut s = System::new();
        let mut disks = Disks::new_with_refreshed_list();
        let mut nets = Networks::new_with_refreshed_list();
        let os = System::long_os_version().unwrap_or_else(|| "Windows".into());
        s.refresh_cpu_all();
        let cpu_name = s.cpus().first().map(|c| c.brand().trim().to_string()).unwrap_or_default();
        let ncpu = s.cpus().len().max(1) as f32;
        let mut known: Option<Vec<String>> = None;
        let (mut startup, mut defender) = (0, None);
        for tick in 0u64.. {
            std::thread::sleep(Duration::from_millis(if tick == 0 { 250 } else { 1000 }));
            s.refresh_cpu_usage();
            s.refresh_memory();
            nets.refresh(true);
            if tick % 3 == 0 {
                disks.refresh(true);
            }
            if tick % 30 == 0 {
                startup = crate::apps::startup_entries().iter().filter(|e| e.on).count();
                defender = defender_on();
            }
            let want = self.want_procs.load(Relaxed);
            if want {
                s.refresh_processes(ProcessesToUpdate::All, true);
            }
            let mut ds: Vec<Disk> = disks
                .iter()
                .filter(|d| d.total_space() > 0)
                .map(|d| Disk { name: d.mount_point().to_string_lossy().trim_end_matches('\\').into(), free: d.available_space(), total: d.total_space(), removable: d.is_removable() })
                .collect();
            ds.sort_by(|a, b| a.name.cmp(&b.name));
            let usb: Vec<String> = ds.iter().filter(|d| d.removable).map(|d| d.name.clone()).collect();
            if let Some(k) = &known {
                self.new_usb.lock().unwrap().extend(usb.iter().filter(|u| !k.contains(u)).cloned());
            }
            known = Some(usb);
            let cpu = s.global_cpu_usage();
            {
                let mut h = self.hist.lock().unwrap();
                h.push(cpu);
                if h.len() > 60 {
                    h.remove(0);
                }
            }
            let mut g = self.snap.lock().unwrap();
            if want {
                g.procs = s
                    .processes()
                    .values()
                    .filter(|p| p.pid().as_u32() > 4)
                    .map(|p| Proc { pid: p.pid().as_u32(), name: p.name().to_string_lossy().into(), cpu: p.cpu_usage() / ncpu, mem: p.memory(), path: p.exe().map(|e| e.display().to_string()).unwrap_or_default() })
                    .collect();
            }
            g.cpu = cpu;
            g.mem_used = s.used_memory();
            g.mem_total = s.total_memory();
            g.disks = ds;
            g.down = nets.values().map(|n| n.received()).sum();
            g.up = nets.values().map(|n| n.transmitted()).sum();
            g.uptime = System::uptime();
            g.os = os.clone();
            g.cpu_name = cpu_name.clone();
            g.startup = startup;
            g.defender = defender;
            g.ready = true;
        }
    }
}
/// Algún antivirus registrado (Defender en ejecución)
fn defender_on() -> Option<bool> {
    let (exists, run) = crate::sys::service_state("WinDefend");
    exists.then_some(run)
}

/// Nota de 0 a 100 y los motivos por los que baja.
pub fn health(s: &Snap, junk: Option<u64>, threats: usize) -> (u32, Vec<(String, u32)>) {
    let mut why: Vec<(String, u32)> = vec![];
    if let Some(c) = s.disks.iter().find(|d| d.name.eq_ignore_ascii_case("C:")) {
        let f = c.free as f32 / c.total as f32;
        if f < 0.10 {
            why.push((format!("Queda poco espacio en C: ({})", crate::sys::human(c.free)), 22));
        } else if f < 0.20 {
            why.push((format!("El disco C: se está llenando ({} libres)", crate::sys::human(c.free)), 9));
        }
    }
    if s.mem_total > 0 {
        let m = s.mem_used as f32 / s.mem_total as f32;
        if m > 0.88 {
            why.push((format!("Memoria casi llena ({:.0} %)", m * 100.0), 14));
        } else if m > 0.75 {
            why.push((format!("Memoria exigida ({:.0} %)", m * 100.0), 6));
        }
    }
    if s.startup > 12 {
        why.push((format!("{} programas arrancan con Windows", s.startup), 12));
    } else if s.startup > 7 {
        why.push((format!("{} programas arrancan con Windows", s.startup), 6));
    }
    if let Some(j) = junk {
        if j > 5 << 30 {
            why.push((format!("{} en archivos innecesarios", crate::sys::human(j)), 14));
        } else if j > 1 << 30 {
            why.push((format!("{} en archivos innecesarios", crate::sys::human(j)), 7));
        }
    }
    if s.uptime > 7 * 86400 {
        why.push((format!("Lleva {} días sin reiniciar", s.uptime / 86400), 6));
    }
    if s.defender == Some(false) {
        why.push(("Defender no está en ejecución".into(), 10));
    }
    if threats > 0 {
        why.push((format!("{threats} amenazas sin resolver"), 30));
    }
    why.sort_by(|a, b| b.1.cmp(&a.1));
    (100u32.saturating_sub(why.iter().map(|w| w.1).sum()), why)
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn nota() {
        let mut s = Snap { mem_total: 100, mem_used: 40, ..Default::default() };
        assert_eq!(health(&s, Some(0), 0).0, 100);
        s.disks.push(Disk { name: "C:".into(), free: 5, total: 100, removable: false });
        s.mem_used = 95;
        let (n, w) = health(&s, Some(6 << 30), 1);
        assert_eq!(n, 100 - 22 - 14 - 14 - 30);
        assert_eq!(w[0].1, 30);
    }
}
