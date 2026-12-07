//! Opt-in physical benches. The test executable is separate from the desktop.

use std::{
    collections::BTreeSet,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use alloy_core::{
    astro::{
        NoiseGate,
        protocol::{Bank, Reply, Request},
        transport::{Context, Gates, HidSession, NativeChange, NativeResult, NativeState},
    },
    inventory::Supervisor,
};

use super::{a50_hid::HidRaw, sysfs::Scanner};

fn open(
    gates: Gates,
    authorized: impl Fn(Option<Request>) -> bool + Send + 'static,
) -> (Context, HidSession<HidRaw>) {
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
        gates,
        authorized,
    )
    .expect("abertura recusada");
    (context.clone(), HidSession::new(context, transport))
}

#[test]
#[ignore = "Gate B: transmite GET aos dispositivos reais; exige autorização específica"]
fn authorized_astro_hid_read() {
    assert_eq!(
        std::env::var("ALLOY_ASTRO_BENCH_READ").as_deref(),
        Ok("approved-read-only")
    );
    let gates = Gates::READ_ONLY;
    let (context, mut session) = open(gates, |_| true);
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

#[test]
#[ignore = "Gate F, G ou H: altera um campo nativo volátil no ASTRO verificado"]
fn authorized_astro_native_change() {
    let mode = std::env::var("ALLOY_ASTRO_NATIVE_BENCH").expect("gate específico obrigatório");
    let gates = match mode.as_str() {
        "approved-sidetone" => Gates {
            sidetone: true,
            ..Gates::READ_ONLY
        },
        "approved-noise-gate" => Gates {
            noise_gate: true,
            ..Gates::READ_ONLY
        },
        "approved-alerts" => Gates {
            alerts: true,
            ..Gates::READ_ONLY
        },
        _ => panic!("gate desconhecido"),
    };
    let inventory = Arc::new(crate::inventory::Inventory::new(None, true));
    let idle_source = move || {
        let audio = inventory.audio();
        let mut sources = audio
            .levels
            .into_iter()
            .filter(|entry| entry.route.role == alloy_core::AudioRole::Microphone);
        let source = sources.next()?;
        if sources.next().is_some() || !source.idle || source.route.muted.is_none() {
            return None;
        }
        Some((source.id, source.generation, source.route.instance))
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    let initial = loop {
        if let Some(initial) = idle_source() {
            break initial;
        }
        assert!(
            Instant::now() < deadline,
            "microfone ASTRO ocioso não confirmado"
        );
        thread::sleep(Duration::from_millis(25));
    };
    let (context, mut session) = open(gates, move |_| idle_source().as_ref() == Some(&initial));
    let mut read = |request| {
        session
            .transact(&context, gates, request, Instant::now(), Instant::now)
            .expect("GET inicial não confirmado")
    };
    assert!(
        matches!(read(Request::Status), Reply::Status(state) if state.permits_battery()),
        "headset indisponível"
    );
    let step = |active| if active == 0 { 1 } else { active - 1 };
    let originals = settings(&mut read);
    let (before, action, original, field) = match mode.as_str() {
        "approved-sidetone" => {
            let NativeState::Sidetone(state) = originals[0] else {
                unreachable!("campo de sidetone da bancada")
            };
            (
                NativeState::Sidetone(state),
                NativeChange::Sidetone(step(state.active)),
                NativeChange::Sidetone(state.active),
                0,
            )
        }
        "approved-noise-gate" => {
            let NativeState::NoiseGate(state) = originals[1] else {
                unreachable!("campo de Noise Gate da bancada")
            };
            let adjacent = match state.active {
                NoiseGate::Home => NoiseGate::Tournament,
                NoiseGate::Tournament => NoiseGate::Home,
                _ => panic!("Gate G só autoriza alternar Casa e Torneio"),
            };
            (
                NativeState::NoiseGate(state),
                NativeChange::NoiseGate(adjacent),
                NativeChange::NoiseGate(state.active),
                1,
            )
        }
        "approved-alerts" => {
            let NativeState::Alerts(state) = originals[2] else {
                unreachable!("campo de alertas da bancada")
            };
            assert_eq!(
                (state.active, state.saved),
                (35, 35),
                "Gate H exige 35/35 inicialmente"
            );
            (
                NativeState::Alerts(state),
                NativeChange::Alerts(34),
                NativeChange::Alerts(state.active),
                2,
            )
        }
        _ => unreachable!("gate filtrado"),
    };
    println!("Estado inicial: {before:?}");
    let started = Instant::now();
    let changed =
        match session.confirm_native_change(&context, gates, action, Some(before), Instant::now) {
            Ok(NativeResult::Confirmed(confirmed)) => confirmed,
            result => panic!("alteração inconclusiva ou divergente; não repetir: {result:?}"),
        };
    println!(
        "Estado confirmado em {} ms: {changed:?}",
        started.elapsed().as_millis()
    );
    let restored =
        session.confirm_native_change(&context, gates, original, Some(changed), Instant::now);
    assert_eq!(restored, Ok(NativeResult::Confirmed(before)));
    let after = settings(&mut |request| {
        session
            .transact(&context, gates, request, Instant::now(), Instant::now)
            .expect("GET após restauração não confirmado")
    });
    assert_eq!(after[field], before);
    assert_eq!(after, originals, "outro ajuste monitorado divergiu");
    println!("Estados ativos e salvos dos três ajustes confirmados após restauração.");
}

fn settings(read: &mut impl FnMut(Request) -> Reply) -> [NativeState; 3] {
    let Reply::Sidetone(sidetone) = read(Request::Sidetone) else {
        panic!("leitura sidetone inválida")
    };
    let Reply::NoiseGate(gate) = read(Request::NoiseGate) else {
        panic!("leitura gate inválida")
    };
    let Reply::AlertVolume {
        bank: Bank::Active,
        percent: active,
    } = read(Request::AlertVolume(Bank::Active))
    else {
        panic!("leitura alerta ativo inválida")
    };
    let Reply::AlertVolume {
        bank: Bank::Saved,
        percent: saved,
    } = read(Request::AlertVolume(Bank::Saved))
    else {
        panic!("leitura alerta salvo inválida")
    };
    [
        NativeState::Sidetone(sidetone),
        NativeState::NoiseGate(gate),
        NativeState::Alerts(alloy_core::astro::NativePercent { active, saved }),
    ]
}

#[test]
#[ignore = "Gate EQ 2: somente GETs na unidade física; exige autorização específica"]
fn authorized_astro_eq_memory_read() {
    use alloy_core::astro::equalizer::memory::read_memory;

    assert_eq!(
        std::env::var("ALLOY_ASTRO_EQ_BENCH").as_deref(),
        Ok("approved-eq-get-only")
    );
    let gates = Gates::READ_ONLY;
    let (context, mut session) = open(gates, |request| {
        request.is_none_or(|operation| {
            matches!(operation, Request::Status | Request::Equalizer(_)) && !operation.modifies()
        })
    });
    let mut query =
        |request| session.transact(&context, gates, request, Instant::now(), Instant::now);
    let first = read_memory(&mut query).expect("primeira leitura EQ completa");
    let second = read_memory(&mut query).expect("segunda leitura EQ completa");
    assert_eq!(first, second, "memória alterada durante o ensaio");
    println!(
        "{}",
        serde_json::to_string_pretty(&second).expect("JSON de bancada")
    );
}
