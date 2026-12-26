//! Ficha del equipo para decidir mejoras.
//! Lo «leído» viene de la tabla SMBIOS de la placa y de Windows. Lo de «referencia» sale de una
//! tabla propia por chipset y generación, porque ninguna placa publica qué procesadores admite.
use crate::sys::human;
use serde::Deserialize;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Slot {
    pub name: String,
    /// 0 = ranura libre
    pub size: u64,
    pub kind: &'static str,
    pub form: u8,
    pub max_mhz: u32,
    pub now_mhz: u32,
    pub maker: String,
    pub part: String,
    pub mv: u16,
}
#[derive(Clone, Default, Debug)]
pub struct Port {
    pub name: String,
    pub kind: String,
    pub used: Option<bool>,
}
#[derive(Clone, Default, Debug)]
pub struct Bios {
    pub board_maker: String,
    pub board: String,
    pub model: String,
    pub bios: String,
    pub chassis: u8,
    pub cpu: String,
    pub sockets: usize,
    pub upgrade: u8,
    pub cores: u16,
    pub threads: u16,
    pub slots: Vec<Slot>,
    pub max_ram: u64,
    pub ports: Vec<Port>,
}
#[derive(Clone, Default, Debug, Deserialize)]
#[serde(default)]
pub struct Drive {
    pub name: String,
    pub media: String,
    pub bus: String,
    pub size: u64,
    pub health: String,
    pub system: bool,
    pub wear: Option<f32>,
    pub hours: Option<u64>,
}
#[derive(Clone, Default, Debug, Deserialize)]
#[serde(default)]
pub struct Gpu {
    pub name: String,
    pub vram: u64,
    pub driver: String,
}
#[derive(Clone, Default, Debug, Deserialize)]
#[serde(default)]
struct Extra {
    drives: Vec<Drive>,
    gpus: Vec<Gpu>,
    mhz: u32,
    l3: u32,
    uefi: bool,
    secure: Option<bool>,
    tpm: Option<String>,
}
/// Datos de referencia de una plataforma
#[derive(Clone, Copy, Debug)]
pub struct Plat {
    pub socket: &'static str,
    pub cpus: &'static str,
    pub top: &'static str,
    pub ram: &'static str,
    pub note: &'static str,
}
#[derive(Clone, Debug)]
pub struct Tip {
    /// 0 urgente, 1 recomendable, 2 informativo
    pub level: u8,
    pub title: String,
    pub why: String,
}
#[derive(Clone, Default, Debug)]
pub struct Info {
    pub b: Bios,
    pub drives: Vec<Drive>,
    pub gpus: Vec<Gpu>,
    pub mhz: u32,
    pub l3: u32,
    pub uefi: bool,
    pub secure: Option<bool>,
    pub tpm: Option<String>,
    pub socket: String,
    pub chipset: Option<&'static str>,
    pub plat: Option<Plat>,
    /// Máximo de memoria que admite el procesador según su fabricante
    pub cpu_ram: Option<(&'static str, u32)>,
    pub tips: Vec<Tip>,
}

/// Marca corta y reconocible
fn brand(s: &str) -> String {
    let l = s.to_lowercase();
    for (k, v) in [("micro-star", "MSI"), ("asustek", "ASUS"), ("gigabyte", "Gigabyte"), ("asrock", "ASRock"), ("hewlett", "HP"), ("dell", "Dell"), ("lenovo", "Lenovo"), ("acer", "Acer"), ("biostar", "Biostar"), ("intel", "Intel")] {
        if l.contains(k) {
            return v.into();
        }
    }
    s.trim_end_matches(['.', ' ']).into()
}
/// Memoria sin decimales sobrantes: 8 GB, no 8.0 GB
pub fn gbs(b: u64) -> String {
    human(b).replace(".0 ", " ")
}
fn free_text(n: usize) -> String {
    if n == 1 { "1 ranura libre".into() } else { format!("{n} ranuras libres") }
}
fn firmware() -> Vec<u8> {
    use windows_sys::Win32::System::SystemInformation::GetSystemFirmwareTable;
    unsafe {
        let sig = u32::from_be_bytes(*b"RSMB");
        let n = GetSystemFirmwareTable(sig, 0, std::ptr::null_mut(), 0);
        let mut v = vec![0u8; n as usize];
        let m = GetSystemFirmwareTable(sig, 0, v.as_mut_ptr() as _, n);
        v.truncate(m.min(n) as usize);
        if v.len() > 8 { v.split_off(8) } else { vec![] }
    }
}
/// Identificador de la placa (SMBIOS tipo 1), o vacío
pub fn uuid() -> String {
    let d = firmware();
    let mut i = 0;
    while i + 4 <= d.len() && d[i + 1] >= 4 {
        let end = i + d[i + 1] as usize;
        if d[i] == 1 && end >= i + 24 {
            return d.get(i + 8..i + 24).map(|u| u.iter().map(|b| format!("{b:02x}")).collect()).unwrap_or_default();
        }
        i = end;
        while i + 1 < d.len() && (d[i] != 0 || d[i + 1] != 0) {
            i += 1;
        }
        i += 2;
    }
    String::new()
}
fn ram_kind(t: u8) -> &'static str {
    match t {
        0x12 => "DDR",
        0x13 => "DDR2",
        0x18 => "DDR3",
        0x1A => "DDR4",
        0x1D => "LPDDR3",
        0x1E => "LPDDR4",
        0x22 => "DDR5",
        0x23 => "LPDDR5",
        _ => "Memoria",
    }
}
/// Recorre las estructuras SMBIOS. Tolera tablas incompletas.
pub fn parse(d: &[u8]) -> Bios {
    let mut b = Bios::default();
    let mut i = 0;
    while i + 4 <= d.len() {
        let (t, len) = (d[i], d[i + 1] as usize);
        if len < 4 || i + len > d.len() {
            break;
        }
        let s = &d[i..i + len];
        let mut e = i + len;
        while e + 1 < d.len() && (d[e] != 0 || d[e + 1] != 0) {
            e += 1;
        }
        let strs: Vec<&[u8]> = d[i + len..e.min(d.len())].split(|c| *c == 0).collect();
        let b1 = |o: usize| s.get(o).copied().unwrap_or(0);
        let b2 = |o: usize| s.get(o..o + 2).map(|x| u16::from_le_bytes([x[0], x[1]])).unwrap_or(0);
        let b4 = |o: usize| s.get(o..o + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]])).unwrap_or(0);
        let st = |o: usize| {
            let v = b1(o) as usize;
            if v == 0 { String::new() } else { strs.get(v - 1).map(|x| String::from_utf8_lossy(x).trim().to_string()).unwrap_or_default() }
        };
        match t {
            0 => b.bios = format!("{} {} ({})", st(4), st(5), st(8)),
            1 => b.model = format!("{} {}", brand(&st(4)), st(5)),
            2 if b.board.is_empty() => {
                b.board_maker = brand(&st(4));
                b.board = st(5);
            }
            3 if b.chassis == 0 => b.chassis = b1(5) & 0x7f,
            4 if b1(5) == 3 => {
                b.sockets += 1;
                if b.cpu.is_empty() && b1(0x18) & 0x40 != 0 {
                    b.cpu = st(0x10);
                    b.upgrade = b1(0x19);
                    let big = |lo: usize, hi: usize| if b1(lo) == 0xff && b2(hi) > 0 { b2(hi) } else { b1(lo) as u16 };
                    b.cores = big(0x23, 0x2a);
                    b.threads = big(0x25, 0x2e);
                }
            }
            9 => {
                let k = b1(5);
                let gen = match k {
                    0x06 => "PCI",
                    0x14..=0x17 => "M.2",
                    0xA5..=0xAA => "PCIe",
                    0xAB..=0xB0 => "PCIe 2.0",
                    0xB1..=0xB6 => "PCIe 3.0",
                    0xB8..=0xBD => "PCIe 4.0",
                    0xBE..=0xC4 => "PCIe 5.0",
                    _ => "Ranura",
                };
                let w = match b1(6) {
                    8 => " x1",
                    9 => " x2",
                    10 => " x4",
                    11 => " x8",
                    13 => " x16",
                    _ => "",
                };
                b.ports.push(Port { name: st(4), kind: format!("{gen}{w}"), used: match b1(7) { 3 => Some(false), 4 => Some(true), _ => None } });
            }
            16 if b1(5) == 3 => {
                let k = b4(7);
                b.max_ram += if k == 0x8000_0000 { b4(0x0f) as u64 | (b4(0x13) as u64) << 32 } else { k as u64 * 1024 };
            }
            17 => {
                let raw = b2(0x0c);
                let size = match raw {
                    0 | 0xffff => 0,
                    0x7fff => (b4(0x1c) as u64 & 0x7fff_ffff) << 20,
                    r if r & 0x8000 != 0 => ((r & 0x7fff) as u64) << 10,
                    r => (r as u64) << 20,
                };
                let hz = |o: usize, x: usize| if b2(o) == 0xffff { b4(x) } else { b2(o) as u32 };
                b.slots.push(Slot { name: st(0x10), size, kind: ram_kind(b1(0x12)), form: b1(0x0e), max_mhz: hz(0x15, 0x54), now_mhz: hz(0x20, 0x58), maker: st(0x17), part: st(0x1a), mv: b2(0x26) });
            }
            127 => break,
            _ => {}
        }
        i = e + 2;
    }
    b
}

fn socket_name(u: u8) -> Option<&'static str> {
    Some(match u {
        0x15 => "LGA775",
        0x19 => "LGA1366",
        0x1B => "AM3",
        0x1D => "LGA1156",
        0x24 => "LGA1155",
        0x26 => "LGA2011",
        0x29 => "FM1",
        0x2A => "FM2",
        0x2B => "LGA2011-3",
        0x2D => "LGA1150",
        0x31 => "AM4",
        0x32 => "LGA1151",
        0x38 => "TR4",
        0x39 => "LGA2066",
        0x3E => "LGA1200",
        0x40 => "LGA1700",
        0x49 => "AM5",
        0x55 => "LGA1851",
        0x20 | 0x22 | 0x23 | 0x2E..=0x30 | 0x33..=0x35 | 0x3A..=0x3C | 0x41..=0x43 | 0x4C | 0x4D | 0x51..=0x54 | 0x56 | 0x57 => "BGA (soldado)",
        _ => return None,
    })
}
/// (fabricante Intel, generación, clase, es de portátil)
#[derive(Debug, PartialEq, Clone, Copy)]
pub struct Cpu {
    pub intel: bool,
    pub gen: u32,
    pub class: u32,
    pub mobile: bool,
}
pub fn cpu_id(n: &str) -> Option<Cpu> {
    let up = n.to_uppercase();
    if let Some(i) = ["I3-", "I5-", "I7-", "I9-"].iter().find_map(|k| up.find(k)) {
        let class = up.as_bytes()[i + 1] as u32 - 48;
        let rest = &up[i + 3..];
        let num: String = rest.chars().take_while(char::is_ascii_digit).collect();
        let suf: String = rest[num.len()..].chars().take_while(char::is_ascii_alphanumeric).collect();
        let v: u32 = num.parse().ok()?;
        let gen = match num.len() {
            5 => v / 1000,
            4 if num.starts_with('1') => v / 100,
            4 => v / 1000,
            3 => 1,
            _ => return None,
        };
        let mobile = suf.contains(['U', 'H', 'P', 'Y', 'M', 'G']) && !matches!(suf.as_str(), "P" if gen < 12);
        return Some(Cpu { intel: true, gen, class, mobile });
    }
    let i = up.find("RYZEN")?;
    let mut w = up[i..].split_whitespace().skip(1);
    let class = w.next()?.parse().ok()?;
    let m = w.find(|x| x.len() >= 4 && x.as_bytes()[..4].iter().all(u8::is_ascii_digit))?;
    Some(Cpu { intel: false, gen: m[..1].parse().ok()?, class, mobile: m[4..].contains(['U', 'H']) })
}
/// Velocidad oficial por generación, solo escritorio y solo donde no hay duda
pub fn cpu_ram(c: &Cpu, kind: &str) -> Option<(&'static str, u32)> {
    if c.mobile {
        return None;
    }
    let five = kind == "DDR5";
    Some(match (c.intel, c.gen) {
        (true, 2) => ("DDR3", 1333),
        (true, 3 | 4) => ("DDR3", 1600),
        (true, 6) => ("DDR4", 2133),
        (true, 7) => ("DDR4", 2400),
        (true, 8 | 9) => ("DDR4", if c.class == 3 { 2400 } else { 2666 }),
        (true, 10) => ("DDR4", if c.class >= 7 { 2933 } else { 2666 }),
        (true, 11) => ("DDR4", 3200),
        (true, 12) => if five { ("DDR5", 4800) } else { ("DDR4", 3200) },
        (true, 13 | 14) => if five { ("DDR5", if c.class == 3 { 4800 } else { 5600 }) } else { ("DDR4", 3200) },
        (false, 1) => ("DDR4", 2666),
        (false, 2) => ("DDR4", 2933),
        (false, 5) => ("DDR4", 3200),
        (false, 7 | 8) => ("DDR5", 5200),
        (false, 9) => ("DDR5", 5600),
        _ => return None,
    })
}

const S1151A: Plat = Plat { socket: "LGA1151 (series 100/200)", cpus: "Intel Core de 6.ª y 7.ª generación", top: "Core i7-7700K", ram: "DDR4-2133 o 2400 (más con chipset Z)", note: "No admite la 8.ª ni la 9.ª generación aunque el zócalo parezca igual." };
const S1151B: Plat = Plat { socket: "LGA1151 (serie 300)", cpus: "Intel Core de 8.ª y 9.ª generación", top: "Core i9-9900K; en placas sencillas es más sensato un i5-9400F o i7-9700", ram: "DDR4-2666 (más con chipset Z)", note: "No admite la 6.ª, 7.ª ni 10.ª generación." };
const S1200A: Plat = Plat { socket: "LGA1200", cpus: "Intel Core de 10.ª generación", top: "Core i9-10900", ram: "DDR4-2666 o 2933, según el procesador", note: "H410 y B460 en general no admiten la 11.ª generación." };
const S1200B: Plat = Plat { socket: "LGA1200", cpus: "Intel Core de 10.ª y 11.ª generación", top: "Core i9-11900K", ram: "DDR4-3200 con 11.ª generación", note: "La 11.ª generación puede requerir actualizar el BIOS." };
const S1700: Plat = Plat { socket: "LGA1700", cpus: "Intel Core de 12.ª, 13.ª y 14.ª generación", top: "Core i9-14900K", ram: "DDR4-3200 o DDR5, según el modelo de placa. Nunca ambas", note: "La 13.ª y la 14.ª pueden requerir actualizar el BIOS." };
const S1851: Plat = Plat { socket: "LGA1851", cpus: "Intel Core Ultra 200S", top: "Core Ultra 9 285K", ram: "DDR5-5600 o más", note: "Solo memoria DDR5." };
const S1150A: Plat = Plat { socket: "LGA1150", cpus: "Intel Core de 4.ª generación", top: "Core i7-4790K", ram: "DDR3-1600", note: "Algunos modelos de 4.ª piden actualizar el BIOS." };
const S1150B: Plat = Plat { socket: "LGA1150", cpus: "Intel Core de 4.ª y 5.ª generación", top: "Core i7-4790K", ram: "DDR3-1600", note: "" };
const S1155A: Plat = Plat { socket: "LGA1155", cpus: "Intel Core de 2.ª generación; varios admiten la 3.ª", top: "Core i7-2600K (o i7-3770 si el BIOS lo permite)", ram: "DDR3-1333", note: "La 3.ª generación depende del BIOS y del chipset." };
const S1155B: Plat = Plat { socket: "LGA1155", cpus: "Intel Core de 2.ª y 3.ª generación", top: "Core i7-3770K", ram: "DDR3-1600", note: "" };
const AM4A: Plat = Plat { socket: "AM4", cpus: "AMD Ryzen 1000 a 5000, según el BIOS", top: "Ryzen 9 5950X; en placas sencillas es más sensato un Ryzen 5 5600 o 7 5700X", ram: "DDR4, hasta 3200 con Ryzen 3000 o 5000", note: "En las series 300 y 400 es imprescindible comprobar la versión de BIOS." };
const AM4B: Plat = Plat { socket: "AM4", cpus: "AMD Ryzen 3000 a 5000", top: "Ryzen 9 5950X; Ryzen 7 5800X3D para juegos", ram: "DDR4-3200", note: "Las primeras unidades piden actualizar el BIOS para Ryzen 5000." };
const AM5: Plat = Plat { socket: "AM5", cpus: "AMD Ryzen 7000, 8000G y 9000", top: "Ryzen 9 9950X", ram: "DDR5-5200 o 5600 oficial", note: "Solo memoria DDR5." };

const CHIPS: &[(&str, Plat)] = &[
    ("H110", S1151A), ("B150", S1151A), ("H170", S1151A), ("Q150", S1151A), ("Q170", S1151A), ("Z170", S1151A), ("B250", S1151A), ("H270", S1151A), ("Q250", S1151A), ("Q270", S1151A), ("Z270", S1151A),
    ("H310", S1151B), ("B360", S1151B), ("B365", S1151B), ("H370", S1151B), ("Q370", S1151B), ("Z370", S1151B), ("Z390", S1151B),
    ("H410", S1200A), ("B460", S1200A), ("H470", S1200B), ("Q470", S1200B), ("Z490", S1200B), ("H510", S1200B), ("B560", S1200B), ("H570", S1200B), ("Z590", S1200B),
    ("H610", S1700), ("B660", S1700), ("H670", S1700), ("Q670", S1700), ("Z690", S1700), ("B760", S1700), ("H770", S1700), ("Z790", S1700),
    ("H810", S1851), ("B860", S1851), ("Z890", S1851),
    ("H81", S1150A), ("B85", S1150A), ("Q85", S1150A), ("Q87", S1150A), ("H87", S1150A), ("Z87", S1150A), ("H97", S1150B), ("Z97", S1150B),
    ("H61", S1155A), ("B65", S1155A), ("H67", S1155A), ("P67", S1155A), ("Q65", S1155A), ("Q67", S1155A), ("Z68", S1155A), ("B75", S1155B), ("H77", S1155B), ("Q75", S1155B), ("Q77", S1155B), ("Z75", S1155B), ("Z77", S1155B),
    ("A320", AM4A), ("B350", AM4A), ("X370", AM4A), ("B450", AM4A), ("X470", AM4A), ("A520", AM4B), ("B550", AM4B), ("X570", AM4B),
    ("A620", AM5), ("B650", AM5), ("X670", AM5), ("B840", AM5), ("B850", AM5), ("X870", AM5),
];
pub fn chipset(board: &str) -> Option<(&'static str, Plat)> {
    let u = board.to_uppercase();
    CHIPS.iter().copied().find(|(c, _)| {
        u.match_indices(c).any(|(i, _)| !u[..i].ends_with(|x: char| x.is_ascii_alphanumeric()) && !u[i + c.len()..].starts_with(|x: char| x.is_ascii_digit()))
    })
}
/// Sin chipset reconocible, se deduce del zócalo y la generación
fn by_socket(s: &str, c: Option<Cpu>) -> Option<Plat> {
    let g = c.map(|c| c.gen).unwrap_or(0);
    Some(match s {
        "LGA1151" if g == 6 || g == 7 => S1151A,
        "LGA1151" if g == 8 || g == 9 => S1151B,
        "LGA1200" => if g == 11 { S1200B } else { S1200A },
        "LGA1700" => S1700,
        "LGA1851" => S1851,
        "LGA1150" => S1150A,
        "LGA1155" => if g == 3 { S1155B } else { S1155A },
        "AM4" => AM4A,
        "AM5" => AM5,
        _ => return None,
    })
}

impl Info {
    pub fn laptop(&self) -> bool {
        matches!(self.b.chassis, 8..=10 | 14 | 30..=32)
    }
    pub fn soldered(&self) -> bool {
        self.socket.starts_with("BGA") || self.laptop()
    }
    pub fn ram(&self) -> u64 {
        self.b.slots.iter().map(|s| s.size).sum()
    }
    pub fn free(&self) -> usize {
        self.b.slots.iter().filter(|s| s.size == 0).count()
    }
    /// Todas las ranuras PCIe marcadas igual suele indicar que la placa no las detecta
    pub fn ports_doubtful(&self) -> bool {
        self.b.ports.len() > 2 && self.b.ports.iter().all(|p| p.used == self.b.ports[0].used)
    }
    pub fn ram_kind(&self) -> &'static str {
        self.b.slots.iter().find(|s| s.size > 0).map(|s| s.kind).unwrap_or("Memoria")
    }
    fn complete(&mut self) {
        let id = cpu_id(&self.b.cpu);
        let sock = socket_name(self.b.upgrade);
        let chip = if self.laptop() { None } else { chipset(&self.b.board) };
        self.chipset = chip.map(|c| c.0);
        self.plat = chip.map(|c| c.1).or_else(|| if self.laptop() { None } else { by_socket(sock.unwrap_or(""), id) });
        self.socket = self.plat.map(|p| p.socket).or(sock).unwrap_or("No publicado por la placa").into();
        self.cpu_ram = id.and_then(|c| cpu_ram(&c, self.ram_kind()));
        self.tips = self.advise();
    }
    fn advise(&self) -> Vec<Tip> {
        let mut t = vec![];
        let mut add = |level, title: String, why: String| t.push(Tip { level, title, why });
        for d in self.drives.iter().filter(|d| !d.health.is_empty() && d.health != "Healthy") {
            add(0, format!("Reemplaza el disco {}", d.name), "Windows informa que no está sano. Copia tus archivos cuanto antes.".into());
        }
        if let Some(d) = self.drives.iter().find(|d| d.system) {
            if d.media == "HDD" {
                add(0, "Pasa Windows a un SSD".into(), "Windows está en un disco mecánico. Es la mejora que más se nota, por encima de más memoria o procesador.".into());
            }
        }
        let (kind, ram) = (self.ram_kind(), self.ram());
        let gb = ram >> 30;
        let used: Vec<&Slot> = self.b.slots.iter().filter(|s| s.size > 0).collect();
        let per = if self.b.slots.is_empty() { 0 } else { self.b.max_ram / self.b.slots.len() as u64 };
        let limit = self.cpu_ram.map(|c| c.1).filter(|_| self.cpu_ram.is_some_and(|c| c.0 == kind));
        let buy = match limit {
            Some(m) => format!("{kind}-{m} o superior (funcionará a {m} MHz salvo que la placa permita más)"),
            _ => format!("{kind}, a la misma velocidad que la instalada"),
        };
        let form = if used.iter().any(|s| s.form == 0x0d) { " en formato SODIMM" } else { "" };
        if gb > 0 && gb < 16 {
            let lv = if gb < 8 { 0 } else { 1 };
            if self.free() > 0 {
                add(lv, format!("Amplía la memoria: tienes {gb} GB"), format!("Tienes {}. Compra {buy}{form}.", free_text(self.free())));
            } else if ram < self.b.max_ram {
                add(lv, format!("Amplía la memoria: tienes {gb} GB"), format!("No quedan ranuras: tendrías que cambiar módulos. Máximo por ranura según la placa: {}. Compra {buy}{form}.", gbs(per)));
            }
        } else if gb >= 16 && self.free() > 0 {
            add(2, format!("La memoria es suficiente: {gb} GB"), format!("Si necesitas más, tienes {} y admite {buy}{form}.", free_text(self.free())));
        }
        if used.len() == 1 && self.b.slots.len() > 1 {
            add(1, "Usa dos módulos iguales".into(), "Con uno solo la memoria trabaja en un canal, a la mitad de ancho de banda. Afecta sobre todo a gráficos integrados.".into());
        }
        let sizes: Vec<u64> = used.iter().map(|s| s.size).collect();
        if used.len() > 1 && sizes.iter().any(|s| *s != sizes[0]) {
            let l: Vec<String> = used.iter().map(|s| gbs(s.size)).collect();
            add(2, "Los módulos de memoria no son iguales".into(), format!("Tienes {}. Funciona, pero parte de la memoria puede quedar en un solo canal. Al comprar, conviene emparejarlos.", l.join(" + ")));
        }
        if let Some(s) = used.iter().find(|s| s.now_mhz > 0 && s.max_mhz > s.now_mhz + 60) {
            match limit {
                Some(m) if s.now_mhz + 60 >= m => add(2, "La memoria va al máximo de tu procesador".into(), format!("El módulo llega a {} MHz, pero el procesador admite {m} de forma oficial.", s.max_mhz)),
                _ => add(1, "La memoria va más lenta de lo que puede".into(), format!("Trabaja a {} MHz y admite {}. Revisa el perfil XMP o EXPO en el BIOS.", s.now_mhz, s.max_mhz)),
            }
        }
        if let Some(p) = self.plat {
            add(2, format!("Procesador: el zócalo admite {}", p.cpus), format!("Lo más potente: {}. {} Confirma el modelo exacto y la versión de BIOS en la web de {}.", p.top, p.note, if self.b.board_maker.is_empty() { "tu placa" } else { &self.b.board_maker }));
        } else if self.soldered() {
            add(2, "El procesador no se puede cambiar".into(), "En casi todos los portátiles va soldado a la placa. Invierte en SSD y memoria.".into());
        }
        t.sort_by_key(|x| x.level);
        t
    }
    /// Texto para enviar a una tienda o a un técnico. No incluye números de serie.
    pub fn sheet(&self) -> String {
        let b = &self.b;
        let mut o = format!("FICHA DEL EQUIPO (Colibrí Mantenimiento PC Beta, JSoft)\r\n\r\nEquipo: {}\r\nPlaca: {} {}\r\nBIOS: {}\r\nProcesador: {} ({} núcleos, {} hilos)\r\nZócalo: {}\r\n", b.model, b.board_maker, b.board, b.bios, b.cpu, b.cores, b.threads, self.socket);
        if let Some(p) = self.plat {
            o += &format!("Admite (referencia): {}\r\nMemoria de la plataforma (referencia): {}\r\n", p.cpus, p.ram);
        }
        if let Some((k, m)) = self.cpu_ram {
            o += &format!("Memoria máxima oficial del procesador (referencia): {k}-{m}\r\n");
        }
        o += &format!("\r\nMemoria: {} en {} de {} ranuras. Máximo según la placa: {}\r\n", gbs(self.ram()), b.slots.len() - self.free(), b.slots.len(), gbs(b.max_ram));
        for s in &b.slots {
            o += &if s.size == 0 { format!("  {}: libre\r\n", s.name) } else { format!("  {}: {} {}-{} a {} MHz, {} {}\r\n", s.name, gbs(s.size), s.kind, s.max_mhz, s.now_mhz, s.maker, s.part) };
        }
        o += "\r\nDiscos:\r\n";
        for d in &self.drives {
            o += &format!("  {} {} {} {}{}\r\n", d.name, human(d.size), d.media, d.bus, if d.system { " (Windows)" } else { "" });
        }
        o += "\r\nGráficos:\r\n";
        for g in &self.gpus {
            o += &format!("  {} {}\r\n", g.name, if g.vram > 0 { gbs(g.vram) } else { String::new() });
        }
        o += "\r\nRecomendaciones:\r\n";
        for t in &self.tips {
            o += &format!("  - {}. {}\r\n", t.title, t.why);
        }
        o
    }
}

const PS: &str = r#"$ErrorActionPreference='SilentlyContinue';
$sys=(Get-Partition -DriveLetter $env:SystemDrive.Substring(0,1)).DiskNumber;
$dr=@(Get-PhysicalDisk | ForEach-Object { $r=$_|Get-StorageReliabilityCounter; [pscustomobject]@{name="$($_.FriendlyName)".Trim();media="$($_.MediaType)";bus="$($_.BusType)";size=[uint64]$_.Size;health="$($_.HealthStatus)";system=("$($_.DeviceId)" -eq "$sys");wear=$r.Wear;hours=$r.PowerOnHours} });
$vr=@{};Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0*' | ForEach-Object { if($_.DriverDesc -and $_.'HardwareInformation.qwMemorySize'){$vr[$_.DriverDesc]=[uint64]$_.'HardwareInformation.qwMemorySize'} };
$gp=@(Get-CimInstance Win32_VideoController | Where-Object {$_.PNPDeviceID -like 'PCI*'} | ForEach-Object { $m=$vr[$_.Name]; if(-not $m){$m=[uint64]$_.AdapterRAM}; [pscustomobject]@{name="$($_.Name)";vram=[uint64]$m;driver="$($_.DriverVersion)"} });
$c=Get-CimInstance Win32_Processor | Select-Object -First 1;
$sb=(Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\SecureBoot\State').UEFISecureBootEnabled;
$t=Get-PnpDevice -Class SecurityDevices -PresentOnly | Where-Object FriendlyName -match 'TPM|plataforma|Platform' | Select-Object -First 1;
$tv=$null;if($t){$tv=if($t.FriendlyName -match '(\d\.\d)'){$Matches[1]}else{'presente'}};
[pscustomobject]@{drives=$dr;gpus=$gp;mhz=[int]$c.MaxClockSpeed;l3=[int]$c.L3CacheSize;uefi=($null -ne $sb);secure=$(if($null -ne $sb){[bool]$sb});tpm=$tv} | ConvertTo-Json -Depth 4 -Compress"#;

pub fn read() -> Info {
    let x: Extra = crate::engine::ps_output(PS).ok().and_then(|s| serde_json::from_str(s.trim()).ok()).unwrap_or_default();
    let mut i = Info { b: parse(&firmware()), drives: x.drives, gpus: x.gpus, mhz: x.mhz, l3: x.l3, uefi: x.uefi, secure: x.secure, tpm: x.tpm, ..Default::default() };
    i.drives.sort_by_key(|d| !d.system);
    i.complete();
    i
}

#[cfg(test)]
mod t {
    use super::*;
    fn c(n: &str) -> (bool, u32, u32, bool) {
        let c = cpu_id(n).unwrap();
        (c.intel, c.gen, c.class, c.mobile)
    }
    #[test]
    fn procesadores() {
        assert_eq!(c("Intel(R) Core(TM) i3-9100F CPU @ 3.60GHz"), (true, 9, 3, false));
        assert_eq!(c("Intel(R) Core(TM) i7-2600 CPU"), (true, 2, 7, false));
        assert_eq!(c("Intel(R) Core(TM) i5-10400"), (true, 10, 5, false));
        assert_eq!(c("Intel(R) Core(TM) i5-1035G1 CPU"), (true, 10, 5, true));
        assert_eq!(c("12th Gen Intel(R) Core(TM) i5-1235U"), (true, 12, 5, true));
        assert_eq!(c("13th Gen Intel(R) Core(TM) i9-13900K"), (true, 13, 9, false));
        assert_eq!(c("AMD Ryzen 5 3600 6-Core Processor"), (false, 3, 5, false));
        assert_eq!(c("AMD Ryzen 7 5800HS with Radeon"), (false, 5, 7, true));
        assert!(cpu_id("AMD Ryzen AI 9 HX 370").is_none() && cpu_id("Intel(R) Celeron(R) N4020").is_none());
        assert_eq!(cpu_ram(&cpu_id("i3-9100F").unwrap(), "DDR4"), Some(("DDR4", 2400)));
        assert_eq!(cpu_ram(&cpu_id("i5-1035G1").unwrap(), "DDR4"), None);
    }
    #[test]
    fn placas() {
        assert_eq!(chipset("B360M MORTAR (MS-7B23)").unwrap().1.socket, S1151B.socket);
        assert_eq!(chipset("PRIME H610M-K D4").unwrap().0, "H610");
        assert_eq!(chipset("GA-H61M-S2PV").unwrap().0, "H61");
        assert_eq!(chipset("ROG STRIX B550-F GAMING").unwrap().0, "B550");
        assert!(chipset("0XHGX6").is_none() && chipset("H8100X").is_none());
    }
    #[test]
    fn smbios_cortado_no_falla() {
        let d = firmware();
        for n in (0..d.len()).step_by(7) {
            parse(&d[..n]);
        }
        parse(&[17, 40, 0, 0]);
        parse(&[17, 4, 0, 0, 0]);
    }
    #[test]
    fn este_equipo() {
        let i = read();
        println!("{}\n{:#?}", i.sheet(), i.b.ports);
        assert!(i.ram() > 0 && !i.b.cpu.is_empty() && !i.drives.is_empty() && i.drives[0].system);
    }
}
