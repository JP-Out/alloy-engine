//! Reconnection of the base over an isolated PipeWire and a disposable /sys.
//! Run by `diagnosticos/astro-reconexao/ensaio.sh`; no device is touched.

use std::{
    collections::BTreeSet,
    fs,
    os::unix::fs::symlink,
    path::Path,
    process::{Child, Command},
};

use alloy_core::{
    AudioRole, DeviceModel, Recognition, TransportAccess,
    inventory::{Observation, Scan},
};

use super::*;
use crate::platform::linux::sysfs::UsbWitness;

const USB: &str = "/sys/devices/pci0000:00/usb1/1-5";
const BUS_PATH: &str = "pci-0000:02:00.0-usb-0:5:1.0";

/// The connected base: a new USB directory and address, and a new card in PipeWire.
struct Base(Child);

impl Base {
    fn connect(address: u32) -> Self {
        let write = |path: &str, data: &str| fs::write(Path::new(USB).join(path), data).unwrap();
        fs::create_dir_all(Path::new(USB).join("1-5:1.0/sound/card0")).unwrap();
        for (path, subsystem, uevent) in [
            ("", "/sys/bus/usb", "DEVTYPE=usb_device\n"),
            ("1-5:1.0", "/sys/bus/usb", "DEVTYPE=usb_interface\n"),
            ("1-5:1.0/sound/card0", "/sys/class/sound", ""),
        ] {
            let path = Path::new(USB).join(path);
            symlink(subsystem, path.join("subsystem")).unwrap();
            fs::write(path.join("uevent"), uevent).unwrap();
        }
        write("busnum", "1\n");
        write("devnum", &format!("{address}\n"));
        symlink("../..", Path::new(USB).join("1-5:1.0/sound/card0/device")).unwrap();
        Self(
            Command::new(std::env::var_os("ALLOY_TEST_BASE").unwrap())
                .arg(BUS_PATH)
                .spawn()
                .unwrap(),
        )
    }

    fn scan() -> Scan {
        let usb = udev::Device::from_syspath(Path::new(USB)).unwrap();
        Scan {
            present: BTreeSet::from([USB.into()]),
            observed: vec![Observation {
                key: USB.into(),
                incarnation: Some(UsbWitness::open(&usb).unwrap().token),
                hid_incarnation: None,
                model: DeviceModel::AstroA50Gen4PcXbox,
                recognition: Recognition::Recognized,
                access: TransportAccess::PermittedByMetadata,
            }],
        }
    }
}

/// The cable is out.
impl Drop for Base {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(USB);
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn wait_for(shared: &Mutex<Published>, done: impl Fn(&AudioState) -> bool) -> AudioState {
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        let audio = shared.lock().unwrap().audio_state();
        if done(&audio) || Instant::now() >= until {
            return audio;
        }
        thread::sleep(Duration::from_millis(20));
    }
}

/// The disposable /sys, and the application's observer over the isolated PipeWire.
fn isolated() -> (Arc<Mutex<Published>>, UsbTargets, Supervisor, Observer) {
    assert_eq!(
        std::env::var("PIPEWIRE_REMOTE").as_deref(),
        Ok("alloy-test")
    );
    assert!(
        Path::new("/sys/alloy-test").exists(),
        "/sys não é o descartável"
    );
    fs::create_dir_all("/run/udev/data").unwrap();
    fs::write(
        "/run/udev/data/+usb:1-5:1.0",
        format!("I:1\nE:ID_PATH={BUS_PATH}\n"),
    )
    .unwrap();
    fs::create_dir_all("/sys/class/sound").unwrap();
    fs::create_dir_all("/sys/bus/usb/devices").unwrap();
    symlink(
        Path::new(USB).join("1-5:1.0/sound/card0"),
        "/sys/class/sound/card0",
    )
    .unwrap();

    let shared = Arc::new(Mutex::new(Published::for_tests()));
    let targets = UsbTargets::default();
    let supervisor = Supervisor::new("reconnection".into());
    let observer = Observer::start(shared.clone(), targets.clone()).unwrap();
    wait_for(&shared, |audio| {
        audio.pipewire == Some(ServiceStatus::Available)
    });
    (shared, targets, supervisor, observer)
}

/// A base that stays connected, for the rehearsal of other benches.
pub(crate) struct IsolatedBase {
    pub published: Arc<Mutex<Published>>,
    pub observer: Observer,
    _base: Base,
}

pub(crate) fn isolated_base() -> IsolatedBase {
    let (published, targets, mut supervisor, observer) = isolated();
    let base = Base::connect(10);
    let devices = supervisor.reconcile(Base::scan(), &BTreeSet::new(), true);
    published
        .lock()
        .unwrap()
        .replace(alloy_core::DiscoveryState::Available, devices);
    targets.replace(&supervisor);
    IsolatedBase {
        published,
        observer,
        _base: base,
    }
}

#[test]
#[ignore = "requer o ambiente isolado de diagnosticos/astro-reconexao/ensaio.sh"]
fn isolated_base_reconnection_recovers_the_three_routes() {
    let (shared, targets, mut supervisor, _observer) = isolated();
    for address in 10..13 {
        let base = Base::connect(address);
        let device = supervisor
            .reconcile(Base::scan(), &BTreeSet::new(), true)
            .into_iter()
            .find(|device| device.connection == alloy_core::ConnectionState::Connected)
            .unwrap();
        targets.replace(&supervisor);
        let audio = wait_for(&shared, |audio| {
            audio.levels.len() == 3 && audio.levels.iter().all(|level| level.writable)
        });
        let read: Vec<_> = audio
            .levels
            .iter()
            .filter(|level| level.id == device.id && level.route.reference_percent.is_some())
            .map(|level| level.route.role)
            .collect();
        for role in [
            AudioRole::GamePlayback,
            AudioRole::ChatPlayback,
            AudioRole::Microphone,
        ] {
            assert!(
                read.contains(&role),
                "endereço {address}: {role:?} sem volume; {audio:#?}"
            );
        }
        drop(base);
        supervisor.reconcile(Scan::default(), &BTreeSet::new(), true);
        targets.replace(&supervisor);
        assert!(
            wait_for(&shared, |audio| audio.levels.is_empty())
                .levels
                .is_empty()
        );
    }
}
