//! Opt-in read-only bench, excluded from desktop builds.

use std::{collections::BTreeSet, time::Instant};

use alloy_core::{
    astro::{
        protocol::{Bank, Reply, Request},
        transport::{Context, Gates, HidSession},
    },
    inventory::Supervisor,
};

use super::{a50_hid::HidRaw, sysfs::Scanner};

#[test]
#[ignore = "Gate B: transmite GET aos dispositivos reais; exige autorização específica"]
fn authorized_astro_hid_read() {
    assert_eq!(
        std::env::var("ALLOY_ASTRO_BENCH_READ").as_deref(),
        Ok("approved-read-only")
    );
    assert_ne!(rustix::process::geteuid().as_raw(), 0);
    let mut scanner = Scanner::default();
    let scan = scanner.enumerate().expect("metadados USB indisponíveis");
    assert_eq!(
        scanner.astro_targets.len(),
        1,
        "esperada uma única unidade ASTRO verificada"
    );
    let paths = scanner.astro_targets.pop().unwrap();
    let key = paths.usb.to_str().expect("caminho do USB");
    let expected_hid = scan
        .observed
        .iter()
        .find(|entry| entry.key == key)
        .and_then(|entry| entry.hid_incarnation.clone())
        .expect("instância HID observada");
    let mut supervisor = Supervisor::new("astro-read-bench".into());
    let devices = supervisor.reconcile(scan, &BTreeSet::new(), true);
    let target = supervisor
        .astro_sessions()
        .remove(key)
        .expect("conexão do A50");
    let device = devices
        .iter()
        .find(|device| device.id == target.id)
        .unwrap();
    let context = Context {
        device: target.id,
        usb_generation: target.generation,
        hid_generation: device.hid_generation.expect("geração HID"),
    };
    let transport = HidRaw::open(
        paths,
        target.incarnation,
        &expected_hid,
        context.clone(),
        || true,
    )
    .expect("abertura recusada");
    let mut session = HidSession::new(context.clone(), transport);
    let gates = Gates {
        read: true,
        ..Gates::default()
    };
    let mut read =
        |request| session.transact(&context, gates, request, Instant::now(), Instant::now);
    for request in [Request::BaseMajor, Request::BaseMinor] {
        println!("{request:?}: {:?}", read(request).expect("versão da base"));
    }
    let Reply::Status(headset) = read(Request::Status).expect("estado do A50") else {
        panic!("tipo de resposta inesperado")
    };
    println!("Estado do headset: {headset:?}");
    if headset.permits_battery() {
        for request in [
            Request::HeadsetMajor,
            Request::HeadsetMinor,
            Request::Battery,
            Request::Sidetone,
            Request::NoiseGate,
            Request::AlertVolume(Bank::Active),
            Request::AlertVolume(Bank::Saved),
        ] {
            println!("{request:?}: {:?}", read(request).expect("consulta ASTRO"));
        }
    }
}
