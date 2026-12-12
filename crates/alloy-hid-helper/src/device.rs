//! Unidade VATA PRO e nó `hidraw` da interface 01, verificados pelo próprio
//! auxiliar, sem confiar em caminhos ou vereditos de quem o invoca.
//!
//! 1. Enumeração passiva do sysfs: todas as unidades `0c45:5004`, com o
//!    veredito de `alloy_core::vata::identity` (revisão, interfaces, nó único da
//!    interface 01, SHA-256 e coleções do descritor). Exatamente uma unidade
//!    compatível, ou recusa.
//! 2. Abertura de `/dev/hidrawN` com `O_NOFOLLOW`, e verificação do descritor
//!    **aberto**: dispositivo de caracteres com o mesmo número do sysfs,
//!    `HIDIOCGRAWINFO` (USB, VID/PID), `HIDIOCGRDESC` (SHA-256 e coleção de
//!    fabricante lidos pelo próprio descritor) e `HIDIOCGRAWPHYS` (`input1`).
//! 3. Nova enumeração depois da abertura: a mesma unidade, o mesmo endereço USB
//!    e o mesmo nó. Uma substituição entre verificação e abertura é recusada.

use std::{
    fs::{self, File},
    io::{self, Read, Write},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::fs::{FileTypeExt, MetadataExt},
    },
    path::{Path, PathBuf},
    time::Duration,
};

use alloy_core::vata::{
    identity::{
        self, CONFIG_INTERFACE, ConfigNode, DescriptorEvidence, Evidence, IdentityVerdict,
        UsbInterface,
    },
    link::{self, Port},
    protocol::REPORT_SIZE,
    reading::{ReportTransport, TransportError},
    writing::Refusal,
};
use sha2::{Digest, Sha256};

const MAX_DESCRIPTOR: u64 = 4096;
const MAX_ATTRIBUTE: u64 = 256;
const MAX_NODES: usize = 512;

/// Raízes do sysfs e do `/dev` (substituídas nos testes).
#[derive(Debug, Clone)]
pub struct Roots {
    pub sys: PathBuf,
    pub dev: PathBuf,
}

impl Default for Roots {
    fn default() -> Self {
        Self {
            sys: PathBuf::from("/sys"),
            dev: PathBuf::from("/dev"),
        }
    }
}

/// Unidade compatível, única, com o nó da interface 01.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    pub usb: PathBuf,
    pub busnum: u32,
    pub devnum: u32,
    pub hidraw: String,
    pub major: u32,
    pub minor: u32,
}

impl Unit {
    /// Conexão USB: barramento, endereço e porta. Muda na reconexão física,
    /// quando o endereço muda, mas não numa reenumeração do hidraw (driver
    /// religado ou nova sondagem do `usbhid`), em que o nó pode ganhar outro
    /// minor sem desconexão. É a chave do bloqueio do auxiliar.
    pub fn connection(&self) -> String {
        let name = self
            .usb
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        format!("b{}d{}:{name}", self.busnum, self.devnum)
    }

    /// Token da unidade: a conexão e o nó aberto. Identifica a leitura e
    /// confere a escrita pedida (`--unit`); não é a chave do bloqueio.
    pub fn token(&self) -> String {
        format!("{}:{}:{}", self.connection(), self.major, self.minor)
    }
}

fn attribute(path: &Path) -> Option<String> {
    let mut text = String::new();
    File::open(path)
        .ok()?
        .take(MAX_ATTRIBUTE)
        .read_to_string(&mut text)
        .ok()?;
    Some(text.trim().to_owned())
}

fn hex_attribute(dir: &Path, name: &str) -> Option<u16> {
    u16::from_str_radix(&attribute(&dir.join(name))?, 16).ok()
}

fn dec_attribute(dir: &Path, name: &str) -> Option<u32> {
    attribute(&dir.join(name))?.parse().ok()
}

fn valid_hidraw(name: &str) -> bool {
    name.strip_prefix("hidraw").is_some_and(|index| {
        !index.is_empty() && index.len() <= 4 && index.bytes().all(|b| b.is_ascii_digit())
    })
}

/// `MAJ:MIN` do sysfs.
fn dev_numbers(text: &str) -> Option<(u32, u32)> {
    let (major, minor) = text.split_once(':')?;
    Some((major.parse().ok()?, minor.parse().ok()?))
}

pub fn descriptor_evidence(descriptor: &[u8]) -> DescriptorEvidence {
    DescriptorEvidence {
        sha256: Sha256::digest(descriptor).into(),
        collections: identity::top_level_collections(descriptor),
    }
}

/// Nó `hidraw` com a sua interface e o seu dispositivo USB.
struct Node {
    name: String,
    hid: PathBuf,
    interface: PathBuf,
    usb: PathBuf,
}

fn nodes(roots: &Roots) -> io::Result<Vec<Node>> {
    let class = roots.sys.join("class/hidraw");
    let mut found = Vec::new();
    for entry in fs::read_dir(&class)?.take(MAX_NODES) {
        let entry = entry?;
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if !valid_hidraw(&name) {
            continue;
        }
        let Ok(hid) = fs::canonicalize(class.join(&name).join("device")) else {
            continue;
        };
        let (Some(interface), Some(usb)) = (
            hid.parent().map(Path::to_path_buf),
            hid.parent().and_then(Path::parent).map(Path::to_path_buf),
        ) else {
            continue;
        };
        if !hid.starts_with(&roots.sys) {
            continue;
        }
        found.push(Node {
            name,
            hid,
            interface,
            usb,
        });
    }
    Ok(found)
}

fn is_vata(usb: &Path) -> bool {
    hex_attribute(usb, "idVendor") == Some(identity::VENDOR_ID)
        && hex_attribute(usb, "idProduct") == Some(identity::PRODUCT_ID)
}

fn interfaces(usb: &Path) -> Vec<UsbInterface> {
    let Some(prefix) = usb
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| format!("{n}:"))
    else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(usb) else {
        return Vec::new();
    };
    entries
        .take(64)
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|n| n.starts_with(&prefix))
        })
        .filter_map(|entry| {
            let dir = entry.path();
            let byte = |name| hex_attribute(&dir, name).and_then(|v| u8::try_from(v).ok());
            Some(UsbInterface {
                number: byte("bInterfaceNumber")?,
                class: byte("bInterfaceClass")?,
                subclass: byte("bInterfaceSubClass")?,
                protocol: byte("bInterfaceProtocol")?,
            })
        })
        .collect()
}

fn read_descriptor(hid: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(hid.join("report_descriptor"))
        .ok()?
        .take(MAX_DESCRIPTOR + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= MAX_DESCRIPTOR && !bytes.is_empty()).then_some(bytes)
}

/// Enumera e escolhe a única unidade compatível.
pub fn discover(roots: &Roots) -> Result<Unit, Refusal> {
    let all = nodes(roots).map_err(|_| Refusal::Unavailable)?;
    let mut units: Vec<PathBuf> = all
        .iter()
        .filter(|node| is_vata(&node.usb))
        .map(|node| node.usb.clone())
        .collect();
    units.sort();
    units.dedup();
    let mut compatible = Vec::new();
    for usb in &units {
        let control: Vec<&Node> = all
            .iter()
            .filter(|node| {
                node.usb == *usb
                    && hex_attribute(&node.interface, "bInterfaceNumber")
                        == Some(u16::from(CONFIG_INTERFACE))
            })
            .collect();
        let config = match control.as_slice() {
            [] => ConfigNode::Missing,
            [node] => {
                ConfigNode::Found(read_descriptor(&node.hid).map(|d| descriptor_evidence(&d)))
            }
            _ => ConfigNode::Ambiguous,
        };
        let evidence = Evidence {
            revision: hex_attribute(usb, "bcdDevice"),
            interfaces: interfaces(usb),
            config,
        };
        if identity::evaluate(&evidence) == IdentityVerdict::Compatible {
            compatible.push(control[0]);
        }
    }
    match compatible.as_slice() {
        [] if units.is_empty() => Err(Refusal::Unavailable),
        [] => Err(Refusal::Identity),
        [node] => {
            let (major, minor) =
                attribute(&roots.sys.join("class/hidraw").join(&node.name).join("dev"))
                    .as_deref()
                    .and_then(dev_numbers)
                    .ok_or(Refusal::Identity)?;
            Ok(Unit {
                usb: node.usb.clone(),
                busnum: dec_attribute(&node.usb, "busnum").ok_or(Refusal::Identity)?,
                devnum: dec_attribute(&node.usb, "devnum").ok_or(Refusal::Identity)?,
                hidraw: node.name.clone(),
                major,
                minor,
            })
        }
        _ => Err(Refusal::Ambiguous),
    }
}

// ioctls do hidraw (linux/hidraw.h).
const IOC_READ: u64 = 2;
const fn ior(number: u64, size: u64) -> u64 {
    (IOC_READ << 30) | (size << 16) | ((b'H' as u64) << 8) | number
}
const HIDIOCGRDESCSIZE: u64 = ior(0x01, 4);
const HIDIOCGRDESC: u64 = ior(0x02, 4 + 4096);
const HIDIOCGRAWINFO: u64 = ior(0x03, 8);
const PHYS_LENGTH: u64 = 256;
const HIDIOCGRAWPHYS: u64 = ior(0x05, PHYS_LENGTH);
const BUS_USB: u32 = 0x03;

#[repr(C)]
struct DevInfo {
    bustype: u32,
    vendor: i16,
    product: i16,
}

#[repr(C)]
struct ReportDescriptor {
    size: u32,
    value: [u8; 4096],
}

/// Verifica o descritor aberto. Puro sobre os valores dos ioctls, para teste.
pub fn verify_opened(info: (u32, u16, u16), descriptor: &[u8], phys: &str) -> bool {
    let evidence = descriptor_evidence(descriptor);
    info == (BUS_USB, identity::VENDOR_ID, identity::PRODUCT_ID)
        && evidence.sha256 == identity::DESCRIPTOR_SHA256
        && evidence.vendor_collection()
        && phys.ends_with(&format!("/input{CONFIG_INTERFACE}"))
}

/// Barramento, VID e PID; descritor; caminho físico.
type Opened = ((u32, u16, u16), Vec<u8>, String);

fn ioctls(file: &File) -> Option<Opened> {
    let fd = file.as_raw_fd();
    let mut info = DevInfo {
        bustype: 0,
        vendor: 0,
        product: 0,
    };
    let mut size: libc::c_int = 0;
    let mut descriptor = ReportDescriptor {
        size: 0,
        value: [0; 4096],
    };
    let mut phys = [0u8; PHYS_LENGTH as usize];
    // SAFETY: cada ioctl recebe um buffer do tamanho codificado no número.
    unsafe {
        if libc::ioctl(fd, HIDIOCGRAWINFO as _, &mut info) < 0
            || libc::ioctl(fd, HIDIOCGRDESCSIZE as _, &mut size) < 0
        {
            return None;
        }
        let size = u32::try_from(size)
            .ok()
            .filter(|size| (1..=4096).contains(size))?;
        descriptor.size = size;
        if libc::ioctl(fd, HIDIOCGRDESC as _, &mut descriptor) < 0
            || libc::ioctl(fd, HIDIOCGRAWPHYS as _, phys.as_mut_ptr()) < 0
        {
            return None;
        }
    }
    let end = phys.iter().position(|b| *b == 0).unwrap_or(phys.len());
    Some((
        (info.bustype, info.vendor as u16, info.product as u16),
        descriptor.value[..descriptor.size as usize].to_vec(),
        String::from_utf8_lossy(&phys[..end]).into_owned(),
    ))
}

/// `hidraw` aberto e verificado. Fechado no `drop`; nunca sai do processo.
pub struct Hidraw {
    file: File,
}

/// Abre o nó da unidade e prova que o descritor aberto é a mesma interface 01.
pub fn open(roots: &Roots, unit: &Unit) -> Result<Hidraw, Refusal> {
    if !valid_hidraw(&unit.hidraw) {
        return Err(Refusal::Identity);
    }
    let path = std::ffi::CString::new(
        roots
            .dev
            .join(&unit.hidraw)
            .into_os_string()
            .into_encoded_bytes(),
    )
    .map_err(|_| Refusal::Identity)?;
    // SAFETY: caminho terminado em NUL.
    let fd = unsafe {
        libc::open(
            path.as_ptr(),
            libc::O_RDWR | libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK | libc::O_NOCTTY,
        )
    };
    if fd < 0 {
        return Err(match io::Error::last_os_error().raw_os_error() {
            // Regra udev ou bit setgid ausentes: problema de instalação.
            Some(libc::EACCES | libc::EPERM) => Refusal::Environment,
            Some(libc::ENOENT | libc::ENODEV | libc::ENXIO) => Refusal::Unavailable,
            _ => Refusal::Identity,
        });
    }
    // SAFETY: descritor recém-aberto, de posse única.
    let file = unsafe { File::from_raw_fd(fd) };
    let meta = file.metadata().map_err(|_| Refusal::Identity)?;
    if !meta.file_type().is_char_device() || meta.rdev() != libc::makedev(unit.major, unit.minor) {
        return Err(Refusal::Identity);
    }
    let (info, descriptor, phys) = ioctls(&file).ok_or(Refusal::Identity)?;
    if !verify_opened(info, &descriptor, &phys) {
        return Err(Refusal::Identity);
    }
    // A unidade ainda é a mesma depois da abertura.
    if discover(roots).as_ref() != Ok(unit) {
        return Err(Refusal::Identity);
    }
    // SAFETY: descritor válido.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err(Refusal::Busy);
    }
    let mut hidraw = Hidraw { file };
    hidraw.drain();
    Ok(hidraw)
}

impl Hidraw {
    /// Descarta, sem examinar, o que chegou antes do primeiro pedido.
    fn drain(&mut self) {
        let mut buffer = [0u8; REPORT_SIZE + 1];
        for _ in 0..link::MAX_FOREIGN_REPORTS {
            let read = (&self.file).read(&mut buffer);
            buffer.fill(0);
            match read {
                Ok(n) if n > 0 => continue,
                _ => break,
            }
        }
        std::hint::black_box(&buffer);
    }
}

fn transport_error(error: &io::Error) -> TransportError {
    match error.raw_os_error() {
        Some(libc::EACCES | libc::EPERM) => TransportError::PermissionDenied,
        Some(libc::ENODEV | libc::ENOENT | libc::ENXIO | libc::EPIPE | libc::ESHUTDOWN) => {
            TransportError::Disconnected
        }
        _ => TransportError::Io,
    }
}

impl Port for Hidraw {
    fn send(&mut self, report: &[u8; REPORT_SIZE]) -> Result<(), TransportError> {
        match (&self.file).write(report) {
            Ok(REPORT_SIZE) => Ok(()),
            Ok(_) => Err(TransportError::Io),
            Err(error) => Err(transport_error(&error)),
        }
    }

    fn receive(
        &mut self,
        buffer: &mut [u8],
        wait: Duration,
    ) -> Result<Option<usize>, TransportError> {
        let mut poll = libc::pollfd {
            fd: self.file.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let millis = wait.as_millis().clamp(1, 1_000) as libc::c_int;
        loop {
            // SAFETY: um pollfd válido.
            let ready = unsafe { libc::poll(&mut poll, 1, millis) };
            if ready < 0 {
                if io::Error::last_os_error().raw_os_error() == Some(libc::EINTR) {
                    continue;
                }
                return Err(TransportError::Io);
            }
            if ready == 0 {
                return Ok(None);
            }
            break;
        }
        if poll.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
            return Err(TransportError::Disconnected);
        }
        match (&self.file).read(buffer) {
            Ok(n) => Ok(Some(n)),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(None),
            Err(error) => Err(transport_error(&error)),
        }
    }
}

impl ReportTransport for Hidraw {
    fn exchange(&mut self, request: &[u8; REPORT_SIZE]) -> Result<Vec<u8>, TransportError> {
        link::exchange(self, request, link::EXCHANGE_TIMEOUT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Descritor documentado (SHA-256 igual a `DESCRIPTOR_SHA256`).
    const DESCRIPTOR: [u8; 113] = [
        0x05, 0x01, 0x09, 0x06, 0xa1, 0x01, 0x85, 0x01, 0x05, 0x07, 0x19, 0x04, 0x29, 0x70, 0x15,
        0x00, 0x25, 0x01, 0x75, 0x01, 0x95, 0x78, 0x81, 0x02, 0xc0, 0x05, 0x01, 0x09, 0x80, 0xa1,
        0x01, 0x85, 0x02, 0x05, 0x01, 0x19, 0x81, 0x29, 0x83, 0x15, 0x00, 0x25, 0x01, 0x95, 0x03,
        0x75, 0x01, 0x81, 0x02, 0x95, 0x01, 0x75, 0x05, 0x81, 0x01, 0xc0, 0x05, 0x0c, 0x09, 0x01,
        0xa1, 0x01, 0x85, 0x03, 0x15, 0x00, 0x26, 0xff, 0x1f, 0x19, 0x00, 0x2a, 0xff, 0x1f, 0x75,
        0x10, 0x95, 0x01, 0x81, 0x00, 0xc0, 0x06, 0x1c, 0xff, 0x09, 0x92, 0xa1, 0x01, 0x85, 0x04,
        0x19, 0x00, 0x2a, 0xff, 0x00, 0x15, 0x00, 0x26, 0xff, 0x00, 0x75, 0x08, 0x95, 0x3f, 0x91,
        0x00, 0x19, 0x00, 0x29, 0xff, 0x81, 0x00, 0xc0,
    ];

    struct Fake {
        dir: tempfile::TempDir,
    }

    impl Fake {
        fn roots(&self) -> Roots {
            Roots {
                sys: fs::canonicalize(self.dir.path()).unwrap(),
                dev: self.dir.path().join("dev"),
            }
        }

        /// Uma unidade `0c45:5004` em `usb_name`, com hidraws 00 e 01.
        fn unit(&self, usb_name: &str, bcd: &str, devnum: u32, nodes: (u32, u32)) {
            let sys = self.dir.path();
            let usb = sys.join("devices").join(usb_name);
            let w = |path: PathBuf, text: &str| {
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, text).unwrap();
            };
            w(usb.join("idVendor"), "0c45\n");
            w(usb.join("idProduct"), "5004\n");
            w(usb.join("bcdDevice"), &format!("{bcd}\n"));
            w(usb.join("busnum"), "3\n");
            w(usb.join("devnum"), &format!("{devnum}\n"));
            for (number, protocol, hidraw, descriptor) in [
                (0u8, "01", nodes.0, &[0x05u8, 0x01][..]),
                (1, "02", nodes.1, &DESCRIPTOR[..]),
            ] {
                let iface = usb.join(format!("{usb_name}:1.{number}"));
                w(iface.join("bInterfaceNumber"), &format!("{number:02x}\n"));
                w(iface.join("bInterfaceClass"), "03\n");
                w(iface.join("bInterfaceSubClass"), "01\n");
                w(iface.join("bInterfaceProtocol"), &format!("{protocol}\n"));
                let hid = iface.join(format!("0003:0C45:5004.{hidraw:04X}"));
                fs::create_dir_all(&hid).unwrap();
                fs::write(hid.join("report_descriptor"), descriptor).unwrap();
                let class = sys.join("class/hidraw").join(format!("hidraw{hidraw}"));
                fs::create_dir_all(&class).unwrap();
                std::os::unix::fs::symlink(&hid, class.join("device")).unwrap();
                fs::write(class.join("dev"), format!("241:{hidraw}\n")).unwrap();
            }
        }
    }

    fn fake() -> Fake {
        let fake = Fake {
            dir: tempfile::tempdir().unwrap(),
        };
        fs::create_dir_all(fake.dir.path().join("class/hidraw")).unwrap();
        fake
    }

    #[test]
    fn the_single_compatible_unit_is_found_with_its_control_node() {
        let fake = fake();
        fake.unit("3-4", "0105", 5, (2, 3));
        let unit = discover(&fake.roots()).unwrap();
        assert_eq!(unit.hidraw, "hidraw3");
        assert_eq!(
            (unit.major, unit.minor, unit.busnum, unit.devnum),
            (241, 3, 3, 5)
        );
        assert_eq!(unit.token(), "b3d5:3-4:241:3");
        assert_eq!(unit.connection(), "b3d5:3-4");
        assert!(alloy_core::vata::wire::valid_unit(&unit.token()));
        assert!(alloy_core::vata::wire::valid_unit(&unit.connection()));
    }

    #[test]
    fn a_reenumerated_hidraw_keeps_the_connection_and_a_reconnection_changes_it() {
        let before = fake();
        before.unit("3-4", "0105", 5, (2, 3));
        let before = discover(&before.roots()).unwrap();
        // Mesmo dispositivo USB (porta e endereço), nós hidraw recriados com
        // outros minors, sem desconexão física.
        let reenumerated = fake();
        reenumerated.unit("3-4", "0105", 5, (6, 7));
        let reenumerated = discover(&reenumerated.roots()).unwrap();
        assert_ne!(reenumerated.token(), before.token());
        assert_eq!(reenumerated.connection(), before.connection());
        // Reconexão física: o endereço muda.
        let reconnected = fake();
        reconnected.unit("3-4", "0105", 6, (2, 3));
        let reconnected = discover(&reconnected.roots()).unwrap();
        assert_ne!(reconnected.connection(), before.connection());
    }

    #[test]
    fn absence_incompatibility_and_ambiguity_are_refused() {
        assert_eq!(discover(&fake().roots()), Err(Refusal::Unavailable));
        let revision = fake();
        revision.unit("3-4", "0106", 5, (2, 3));
        assert_eq!(discover(&revision.roots()), Err(Refusal::Identity));
        let two = fake();
        two.unit("3-4", "0105", 5, (2, 3));
        two.unit("3-5", "0105", 6, (4, 5));
        assert_eq!(discover(&two.roots()), Err(Refusal::Ambiguous));
        // Descritor alterado na interface 01.
        let altered = fake();
        altered.unit("3-4", "0105", 5, (2, 3));
        let descriptor = fs::canonicalize(altered.dir.path().join("class/hidraw/hidraw3/device"))
            .unwrap()
            .join("report_descriptor");
        let mut bytes = DESCRIPTOR.to_vec();
        bytes[0] ^= 1;
        fs::write(descriptor, bytes).unwrap();
        assert_eq!(discover(&altered.roots()), Err(Refusal::Identity));
    }

    #[test]
    fn the_opened_descriptor_must_be_the_vendor_interface() {
        let phys = "usb-0000:0b:00.3-4/input1";
        assert!(verify_opened((3, 0x0c45, 0x5004), &DESCRIPTOR, phys));
        assert!(!verify_opened(
            (3, 0x0c45, 0x5004),
            &DESCRIPTOR,
            "usb-0000:0b:00.3-4/input0"
        ));
        assert!(!verify_opened((5, 0x0c45, 0x5004), &DESCRIPTOR, phys));
        assert!(!verify_opened((3, 0x0c45, 0x5005), &DESCRIPTOR, phys));
        assert!(!verify_opened(
            (3, 0x0c45, 0x5004),
            &DESCRIPTOR[..100],
            phys
        ));
    }

    #[test]
    fn a_node_that_is_not_the_verified_character_device_is_refused() {
        let fake = fake();
        fake.unit("3-4", "0105", 5, (2, 3));
        let roots = fake.roots();
        let unit = discover(&roots).unwrap();
        // Nó ausente.
        assert_eq!(open(&roots, &unit).err(), Some(Refusal::Unavailable));
        // Arquivo comum no lugar do nó.
        fs::create_dir_all(&roots.dev).unwrap();
        fs::write(roots.dev.join("hidraw3"), b"").unwrap();
        assert_eq!(open(&roots, &unit).err(), Some(Refusal::Identity));
        // Link simbólico para outro dispositivo: O_NOFOLLOW recusa.
        fs::remove_file(roots.dev.join("hidraw3")).unwrap();
        std::os::unix::fs::symlink("/dev/null", roots.dev.join("hidraw3")).unwrap();
        assert_eq!(open(&roots, &unit).err(), Some(Refusal::Identity));
        // Nome de nó forjado.
        let forged = Unit {
            hidraw: "../null".into(),
            ..unit
        };
        assert_eq!(open(&roots, &forged).err(), Some(Refusal::Identity));
    }

    #[test]
    fn ioctl_numbers_match_linux_hidraw_h() {
        assert_eq!(HIDIOCGRDESCSIZE, 0x8004_4801);
        assert_eq!(HIDIOCGRDESC, 0x9004_4802);
        assert_eq!(HIDIOCGRAWINFO, 0x8008_4803);
        assert_eq!(HIDIOCGRAWPHYS, 0x8100_4805);
        assert_eq!(std::mem::size_of::<DevInfo>(), 8);
        assert_eq!(std::mem::size_of::<ReportDescriptor>(), 4100);
    }
}
