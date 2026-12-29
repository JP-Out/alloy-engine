//! Opt-in physical benches. The test executable is separate from the desktop.

use std::{
    collections::BTreeSet,
    fs::{File, OpenOptions},
    io::Write,
    os::unix::fs::OpenOptionsExt,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use alloy_core::{
    astro::{
        HeadsetState, NoiseGate,
        equalizer::memory::{EqMemory, EqReport, EqSlotBanks},
        protocol::{Bank, REPORT_SIZE, Reply, Request},
        transport::{
            Context, Gates, HidSession, NativeChange, NativeResult, NativeState, ReportIo,
        },
    },
    inventory::Supervisor,
    operations::OperationError,
};

use super::{a50_hid::HidRaw, sysfs::Scanner};

fn open(
    gates: Gates,
    authorized: impl Fn(Option<Request>) -> bool + Send + 'static,
) -> (Context, HidSession<HidRaw>) {
    let (context, transport) = open_transport(gates, authorized);
    (context.clone(), HidSession::new(context, transport))
}

fn open_transport(
    gates: Gates,
    authorized: impl Fn(Option<Request>) -> bool + Send + 'static,
) -> (Context, HidRaw) {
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
        // Bench binaries do not take the shared lock: isolate them (TESTING.md).
        None,
        authorized,
    )
    .expect("abertura recusada");
    (context, transport)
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
    let inventory = Arc::new(crate::inventory::Inventory::new(None, true, None));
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

fn eq_backup_query(request: Request) -> bool {
    matches!(
        request,
        Request::Status | Request::Sidetone | Request::NoiseGate | Request::AlertVolume(_)
    ) || matches!(request, Request::Equalizer(report) if !report.modifies())
}

const SLOT_ONE_ACTIVE_NAME: Request = Request::Equalizer(EqReport::Name(1, Bank::Active));

// Used only by the ignored GET benches. A separate opt-in may retain the
// single rejected slot-name frame in a new private file.
struct EqGetTrace {
    transport: HidRaw,
    rejected_name: Option<File>,
}

impl ReportIo for EqGetTrace {
    fn exchange(
        &mut self,
        context: &Context,
        request: Request,
        deadline: Instant,
    ) -> Result<[u8; REPORT_SIZE], OperationError> {
        let reply = self
            .transport
            .exchange(context, request, deadline)
            .inspect_err(|error| {
                eprintln!("GET {request:?}: erro antes do decode: {error:?}");
            })?;
        if request.decode(&reply).is_err() {
            eprintln!(
                "GET {request:?}: cabeçalho rejeitado ou payload inválido (id=0x{:02x}, status=0x{:02x}, comprimento={})",
                reply[0], reply[1], reply[2]
            );
            if request == SLOT_ONE_ACTIVE_NAME
                && let Some(mut file) = self.rejected_name.take()
            {
                file.write_all(&reply)
                    .expect("registrar somente o GET de nome rejeitado");
                file.sync_data().expect("sincronizar o arquivo privado");
            }
        }
        Ok(reply)
    }

    fn close(&mut self) {
        self.transport.close();
    }
}

struct EqNameTrace<'a> {
    transport: HidRaw,
    names: &'a std::cell::RefCell<Vec<Vec<u8>>>,
}

impl ReportIo for EqNameTrace<'_> {
    fn exchange(
        &mut self,
        context: &Context,
        request: Request,
        deadline: Instant,
    ) -> Result<[u8; REPORT_SIZE], OperationError> {
        let reply = self.transport.exchange(context, request, deadline)?;
        if matches!(request, Request::Equalizer(EqReport::Name(..))) {
            let end = 3 + usize::from(reply[2]);
            let body = reply.get(3..end).ok_or(OperationError::Malformed)?;
            self.names.borrow_mut().push(body.to_vec());
        }
        Ok(reply)
    }

    fn close(&mut self) {
        self.transport.close();
    }
}

#[test]
#[ignore = "Gate 4D: leitura ou reenvio explícito do nome original do slot 02"]
fn authorized_astro_eq_replay_original_name() {
    use std::{cell::RefCell, sync::Mutex};

    use alloy_core::astro::equalizer::memory::{EqReply, read_memory};

    let send = match std::env::var("ALLOY_ASTRO_EQ_BENCH").as_deref() {
        Ok("approved-eq-name-replay-read") => false,
        Ok("approved-eq-name-replay-send") => true,
        _ => panic!("gate específico obrigatório"),
    };
    let backup =
        std::env::var_os("ALLOY_ASTRO_EQ_NAME_BASELINE").expect("backup privado obrigatório");
    let gates = Gates {
        eq_volatile_bench: send,
        ..Gates::READ_ONLY
    };
    let permitted = Arc::new(Mutex::new(None::<Request>));
    let scope = Arc::clone(&permitted);
    let (context, transport) = open_transport(gates, move |request| {
        request.is_none_or(|request| {
            eq_backup_query(request) || *scope.lock().unwrap() == Some(request)
        })
    });
    let names = RefCell::new(Vec::new());
    let mut session = HidSession::new(
        context.clone(),
        EqNameTrace {
            transport,
            names: &names,
        },
    );
    let mut query =
        |request| session.transact(&context, gates, request, Instant::now(), Instant::now);
    let snapshot = |mut query: &mut dyn FnMut(Request) -> Result<Reply, OperationError>| {
        names.borrow_mut().clear();
        let memory = read_memory(&mut query).expect("leitura dos seis bancos");
        let raw_names = names.take();
        assert_eq!(raw_names.len(), 6);
        assert_eq!(memory.active_slot, 3, "manter slot 03 em uso");
        assert!(memory.slots.iter().all(EqSlotBanks::active_matches_saved));
        let mut original_names = raw_names[2..4].iter().map(|body| {
            let [0x6e, 2, bytes @ ..] = body.as_slice() else {
                panic!("resposta inesperada do slot 02")
            };
            let end = bytes
                .iter()
                .position(|byte| *byte == 0)
                .expect("NUL obrigatório");
            assert!((1..=11).contains(&end));
            assert!(bytes[..end].iter().all(|byte| (32..=126).contains(byte)));
            assert!(
                bytes[end..].iter().all(|byte| *byte == 0),
                "bytes adicionais no slot 02"
            );
            let mut name = [0; 11];
            name[..end].copy_from_slice(&bytes[..end]);
            name
        });
        let name = original_names.next().unwrap();
        assert_eq!(original_names.next(), Some(name));
        let native = settings(&mut |request| query(request).expect("leitura dos ajustes nativos"));
        let evidence = format!(
            "{}\n{raw_names:?}\n{native:?}\n",
            serde_json::to_string(&memory).unwrap()
        );
        (name, evidence)
    };
    let baseline = snapshot(&mut query);
    assert!(
        snapshot(&mut query) == baseline,
        "leituras de pré-condição divergentes"
    );
    if !send {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(backup)
            .expect("criar backup privado");
        file.write_all(baseline.1.as_bytes())
            .expect("registrar backup");
        file.sync_all().expect("sincronizar backup");
        println!(
            "Pré-condição confirmada: slot 03 em uso e nomes sem extensão nos dois bancos do slot 02. Somente GET."
        );
        return;
    }
    assert!(
        std::fs::read(backup).expect("ler backup aprovado") == baseline.1.as_bytes(),
        "estado divergiu do backup da pré-condição"
    );
    let request = Request::Equalizer(EqReport::SetName(2, baseline.0));
    *permitted.lock().unwrap() = Some(request);
    let result = query(request);
    *permitted.lock().unwrap() = None;
    assert_eq!(
        result,
        Ok(Reply::Equalizer(EqReply::Echo)),
        "envio inconclusivo; parar sem repetir"
    );
    assert!(
        snapshot(&mut query) == baseline,
        "releitura integral divergiu do backup"
    );
    assert!(
        snapshot(&mut query) == baseline,
        "segunda releitura divergiu do backup"
    );
    println!(
        "Um SET_NAME confirmado. Seis bancos, seis corpos de nome e ajustes nativos iguais ao backup."
    );
}

fn print_private_name_payloads(memory: &EqMemory) {
    for (index, slot) in memory.slots.iter().enumerate() {
        for bank in [Bank::Active, Bank::Saved] {
            if let Some(payload) = slot.unverified_name_payload(bank) {
                println!(
                    "Backup privado do nome físico: slot {}, banco {bank:?}, payload {payload:02x?}",
                    index + 1
                );
            }
        }
    }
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
    let (context, transport) = open_transport(gates, |request| request.is_none_or(eq_backup_query));
    let mut session = HidSession::new(
        context.clone(),
        EqGetTrace {
            transport,
            rejected_name: None,
        },
    );
    let mut query = |request| {
        let reply = session.transact(&context, gates, request, Instant::now(), Instant::now);
        eprintln!(
            "GET {request:?}: {}",
            if reply.is_ok() {
                "aceito"
            } else {
                "interrompido"
            }
        );
        reply
    };
    let first = read_memory(&mut query).expect("primeira leitura EQ completa");
    let native = settings(&mut |request| query(request).expect("leitura nativa do backup"));
    let second = read_memory(&mut query).expect("segunda leitura EQ completa");
    assert_eq!(first, second, "memória alterada durante o ensaio");
    assert_eq!(
        settings(&mut |request| query(request).expect("confirmação do backup nativo")),
        native,
        "ajuste nativo alterado durante o ensaio"
    );
    println!("Ajustes nativos ativos e salvos confirmados: {native:?}");
    print_private_name_payloads(&second);
    println!("Memória EQ (JSON):");
    println!(
        "{}",
        serde_json::to_string_pretty(&second).expect("JSON de bancada")
    );
}

#[test]
#[ignore = "Diagnóstico EQ: consulta só o nome ativo do slot 1 após verificar o fone"]
fn authorized_astro_eq_slot_one_name_frame() {
    assert_eq!(
        std::env::var("ALLOY_ASTRO_EQ_BENCH").as_deref(),
        Ok("approved-eq-name-frame")
    );
    let output =
        std::env::var_os("ALLOY_ASTRO_EQ_REJECTED_NAME_FILE").expect("destino privado obrigatório");
    let rejected_name = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(output)
        .expect("criar arquivo exclusivo para o relatório rejeitado");
    let gates = Gates::READ_ONLY;
    let (context, transport) = open_transport(gates, |request| {
        request.is_none_or(|request| matches!(request, Request::Status | SLOT_ONE_ACTIVE_NAME))
    });
    let mut session = HidSession::new(
        context.clone(),
        EqGetTrace {
            transport,
            rejected_name: Some(rejected_name),
        },
    );
    assert!(
        matches!(
            session.transact(
                &context,
                gates,
                Request::Status,
                Instant::now(),
                Instant::now
            ),
            Ok(Reply::Status(HeadsetState::On | HeadsetState::Docked))
        ),
        "estado do fone indisponível"
    );
    match session.transact(
        &context,
        gates,
        SLOT_ONE_ACTIVE_NAME,
        Instant::now(),
        Instant::now,
    ) {
        Ok(_) => println!("Nome ativo do slot 1 aceito pelo decodificador."),
        Err(error) => panic!("GET de nome interrompido, sem repetição: {error:?}"),
    }
}

#[test]
#[ignore = "Gates EQ 3/4: alteração volátil real e reversível; exigem autorização específica"]
fn authorized_astro_eq_reversible_trial() {
    use std::cell::RefCell;

    use alloy_core::astro::equalizer::{
        EqBands,
        memory::{EqMemoryIntent, EqReply, await_active_slot, read_memory, verify_volatile},
    };
    let mode = std::env::var("ALLOY_ASTRO_EQ_BENCH").expect("gate específico obrigatório");
    let slot: u8 = std::env::var("ALLOY_ASTRO_EQ_SLOT")
        .expect("destino autorizado obrigatório")
        .parse()
        .expect("destino 1 a 3");
    assert!((1..=3).contains(&slot));
    let expected_slot: u8 = std::env::var("ALLOY_ASTRO_EQ_ORIGINAL_SLOT")
        .expect("slot em uso autorizado obrigatório")
        .parse()
        .expect("slot em uso de 1 a 3");
    assert!((1..=3).contains(&expected_slot));
    assert_ne!(slot, expected_slot);
    let gates = match mode.as_str() {
        "approved-eq-activate" => Gates {
            eq_activate_bench: true,
            ..Gates::READ_ONLY
        },
        "approved-eq-gain" | "approved-eq-frequency" | "approved-eq-q12" | "approved-eq-name" => {
            Gates {
                eq_volatile_bench: true,
                ..Gates::READ_ONLY
            }
        }
        _ => panic!("gate EQ desconhecido"),
    };

    let gate = mode.clone();
    let allowed_activation_slots = Arc::new(std::sync::atomic::AtomicU8::new(0));
    let activation_scope = Arc::clone(&allowed_activation_slots);
    let (context, session) = open(gates, move |request| match request {
        None => true,
        Some(request) if eq_backup_query(request) => true,
        Some(Request::Equalizer(EqReport::Activate(n))) if (1..=3).contains(&n) => {
            gate == "approved-eq-activate"
                && activation_scope.load(std::sync::atomic::Ordering::Acquire) & (1 << n) != 0
        }
        Some(Request::Equalizer(EqReport::SetGains(n, _))) => {
            gate == "approved-eq-gain" && n == slot
        }
        Some(Request::Equalizer(EqReport::SetName(n, _))) => {
            gate == "approved-eq-name" && n == slot
        }
        Some(Request::Equalizer(EqReport::SetBand(n, item))) => {
            n == slot
                && item.index == 3
                && matches!(gate.as_str(), "approved-eq-frequency" | "approved-eq-q12")
        }
        _ => false,
    });
    let session = RefCell::new(session);
    let query = |request| {
        session
            .borrow_mut()
            .transact(&context, gates, request, Instant::now(), Instant::now)
    };
    let read = || read_memory(&mut |request| query(request));
    let send = |report| {
        if query(Request::Equalizer(report))? != Reply::Equalizer(EqReply::Echo) {
            return Err(OperationError::Malformed);
        }
        if let EqReport::Activate(target) = report {
            let previous = if target == slot { expected_slot } else { slot };
            await_active_slot(
                previous,
                target,
                || match query(Request::Equalizer(EqReport::ActiveSlot))? {
                    Reply::Equalizer(EqReply::Slot(n)) => Ok(n),
                    _ => Err(OperationError::Malformed),
                },
                || thread::sleep(Duration::from_millis(100)),
            )
            .map_err(|error| {
                eprintln!("Confirmação do slot após envio interrompida: {error:?}");
                OperationError::Partial
            })?;
        }
        Ok(())
    };
    let original = read().expect("snapshot inicial completo");
    assert_eq!(
        original.active_slot, expected_slot,
        "slot em uso difere do autorizado"
    );
    let monitor_native = || {
        settings(&mut |request| query(request).expect("leitura nativa para proteção do ensaio EQ"))
    };
    let native = monitor_native();
    assert_eq!(read().expect("segunda leitura"), original);
    assert_eq!(
        monitor_native(),
        native,
        "ajustes nativos mudaram antes do ensaio"
    );
    assert!(
        original.slots.iter().all(EqSlotBanks::active_matches_saved),
        "EQ tem alterações voláteis anteriores; cancelar bancada"
    );
    let source = original.slots[usize::from(slot - 1)].active.clone();
    let (change, restore) = if gates.eq_activate_bench {
        assert_ne!(original.active_slot, slot, "escolher outro slot");
        allowed_activation_slots.store(
            (1 << original.active_slot) | (1 << slot),
            std::sync::atomic::Ordering::Release,
        );
        (
            EqMemoryIntent::Activate { slot },
            EqMemoryIntent::Activate {
                slot: original.active_slot,
            },
        )
    } else {
        assert_ne!(
            original.active_slot, slot,
            "escolher um destino fora de uso"
        );
        let mut value = source.clone();
        let mut bands = *value.bands.as_array();
        let item = &mut bands[2];
        match mode.as_str() {
            "approved-eq-gain" => item.gain_db += if item.gain_db == 7 { -1 } else { 1 },
            "approved-eq-frequency" => {
                item.frequency_hz = if item.frequency_hz == 15000 {
                    14999
                } else {
                    item.frequency_hz + 1
                };
            }
            "approved-eq-q12" => {
                item.bandwidth_raw = if item.bandwidth_raw == 12288 {
                    12287
                } else {
                    item.bandwidth_raw + 1
                };
            }
            "approved-eq-name" => {
                value.name = if source.name == "ALLOY TEST" {
                    "ALLOY EQ"
                } else {
                    "ALLOY TEST"
                }
                .into();
            }
            _ => unreachable!(),
        }
        value.bands = EqBands::try_from(bands).expect("alteração dentro dos limites");
        (
            EqMemoryIntent::Apply {
                slot,
                values: value,
            },
            EqMemoryIntent::Apply {
                slot,
                values: source,
            },
        )
    };
    println!(
        "Estado original verificado. Backup privado: {}",
        serde_json::to_string(&original).expect("serializar snapshot")
    );
    print_private_name_payloads(&original);
    println!("Ajustes nativos ativos e salvos antes do ensaio: {native:?}");
    <std::io::Stdout as std::io::Write>::flush(&mut std::io::stdout())
        .expect("backup privado deve ser registrado antes de modificar");
    let confirmed = verify_volatile(&original, &change, read, send)
        .expect("alteração inconclusiva; interromper e inspecionar, sem repetir o SET");
    assert_ne!(confirmed, original, "nenhuma alteração confirmada");
    println!(
        "Último estado próprio confirmado: {}",
        serde_json::to_string(&confirmed).expect("serializar confirmação")
    );
    print_private_name_payloads(&confirmed);
    assert_eq!(
        monitor_native(),
        native,
        "ajustes nativos mudaram após o envio; interromper"
    );
    let restored = verify_volatile(&confirmed, &restore, read, send)
        .expect("restauração inconclusiva; interromper e inspecionar, sem repetir o SET");
    assert_eq!(restored, original, "releitura final divergiu do backup");
    assert_eq!(
        monitor_native(),
        native,
        "ajustes nativos finais divergiram do backup"
    );
    println!("Alteração volátil e restauração confirmadas nos dois bancos.");
}

// REF-013/017 (18/12/2026, TESTING.md). Each mode is a separate authorization:
// A `approved-inuse-gain`: volatile cut on the slot in use, twice, for listening.
// `approved-inuse-listen`: every band at -7 dB on the slot in use, with
//   (`reactivate`) or without (`write`) a pass through another slot.
// `approved-inuse-measure`: the same phases with timestamps, sidetone at 0,
//   for diagnosticos/astro_eq_acustica/medir.sh.
// B `approved-activate-edited`: activates a slot holding an unsaved edit and back.
// C `approved-save-scope`: one SAVE_VALUES with the destination pending; native
//   pairs already pending are the probe for the scope of the command.
// D `approved-save-check`: GET only, after a power cycle.
// E `approved-save-restore`: volatile restore and, when needed, one SAVE_VALUES.

fn ref_state(
    memory: &EqMemory,
    native: &alloy_core::astro::equalizer::save_preflight::KnownNativeBanks,
) -> serde_json::Value {
    let payloads: Vec<_> = memory
        .slots
        .iter()
        .map(|slot| {
            [Bank::Active, Bank::Saved].map(|bank| {
                slot.unverified_name_payload(bank)
                    .map(|bytes| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>())
            })
        })
        .collect();
    serde_json::json!({ "eq": memory, "payloads": payloads, "native": native })
}

fn ref_diff(path: &str, a: &serde_json::Value, b: &serde_json::Value, out: &mut Vec<String>) {
    use serde_json::Value::{Array, Null, Object};
    match (a, b) {
        (Object(x), Object(y)) => {
            for key in x.keys().chain(y.keys().filter(|key| !x.contains_key(*key))) {
                let (p, q) = (x.get(key).unwrap_or(&Null), y.get(key).unwrap_or(&Null));
                ref_diff(&format!("{path}/{key}"), p, q, out);
            }
        }
        (Array(x), Array(y)) if x.len() == y.len() => {
            for (index, (p, q)) in x.iter().zip(y).enumerate() {
                ref_diff(&format!("{path}/{index}"), p, q, out);
            }
        }
        _ if a != b => out.push(format!("{path}: {a} → {b}")),
        _ => {}
    }
}

fn ref_diffs(a: &serde_json::Value, b: &serde_json::Value) -> Vec<String> {
    let mut out = Vec::new();
    ref_diff("", a, b, &mut out);
    out
}

fn ref_only_active(diffs: &[String]) -> bool {
    diffs.iter().all(|diff| {
        diff.split(':')
            .next()
            .is_some_and(|path| path.split('/').any(|segment| segment == "active"))
    })
}

fn ref_record_dir() -> std::path::PathBuf {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};
    let dir = std::path::PathBuf::from(
        std::env::var("ALLOY_ASTRO_REF_RECORD").expect("diretório privado obrigatório"),
    );
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .expect("criar o diretório privado");
    let meta = std::fs::metadata(&dir).expect("metadados do diretório privado");
    assert_eq!(
        meta.mode() & 0o077,
        0,
        "diretório privado acessível a outros"
    );
    assert_eq!(meta.uid(), rustix::process::geteuid().as_raw());
    dir
}

fn ref_write(dir: &std::path::Path, name: &str, value: &serde_json::Value) {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(dir.join(name))
        .expect("registro privado já existe; não repetir a etapa");
    file.write_all(serde_json::to_string_pretty(value).unwrap().as_bytes())
        .expect("gravar registro privado");
    file.sync_all().expect("sincronizar registro privado");
    File::open(dir)
        .and_then(|d| d.sync_all())
        .expect("sincronizar o diretório");
}

fn ref_load(dir: &std::path::Path, name: &str) -> Option<serde_json::Value> {
    let text = std::fs::read_to_string(dir.join(name)).ok()?;
    Some(serde_json::from_str(&text).expect("registro privado legível"))
}

fn ref_notify(message: &str) {
    println!("{message}");
    <std::io::Stdout as std::io::Write>::flush(&mut std::io::stdout()).ok();
    let _ = std::process::Command::new("notify-send")
        .args([
            "-a",
            "Alloy · bancada",
            "-t",
            "5000",
            "Bancada ASTRO",
            message,
        ])
        .status();
}

#[test]
#[ignore = "REF-013/017: escrita e gravação reais no ASTRO; cada modo exige autorização específica"]
fn authorized_astro_ref_013_017() {
    use std::cell::{Cell, RefCell};

    use super::a50_memory::{read_firmware, validated};
    use alloy_core::astro::{
        equalizer::{
            EqBands,
            memory::{
                EqMemoryIntent, EqReply, EqSlotValues, await_active_slot, read_memory,
                verify_volatile,
            },
        },
        transport::read_known_native,
    };

    let mode = std::env::var("ALLOY_ASTRO_REF_BENCH").expect("modo específico obrigatório");
    assert!(
        [
            "approved-inuse-gain",
            "approved-inuse-listen",
            "approved-inuse-measure",
            "approved-activate-edited",
            "approved-save-scope",
            "approved-save-check",
            "approved-save-restore",
        ]
        .contains(&mode.as_str()),
        "modo desconhecido"
    );
    let slot_env = |name: &str| -> u8 {
        let value: u8 = std::env::var(name)
            .unwrap_or_else(|_| panic!("{name} obrigatório"))
            .parse()
            .expect("slot de 1 a 3");
        assert!((1..=3).contains(&value));
        value
    };
    let original_slot = slot_env("ALLOY_ASTRO_EQ_ORIGINAL_SLOT");
    let target = match mode.as_str() {
        "approved-inuse-gain" | "approved-save-check" => original_slot,
        _ => slot_env("ALLOY_ASTRO_EQ_SLOT"),
    };
    let save = matches!(
        mode.as_str(),
        "approved-save-scope" | "approved-save-restore"
    );
    let gates = Gates {
        eq_volatile_bench: mode != "approved-save-check",
        eq_activate_bench: matches!(
            mode.as_str(),
            "approved-activate-edited" | "approved-inuse-listen" | "approved-inuse-measure"
        ),
        sidetone: mode == "approved-inuse-measure" || save,
        eq_save: save,
        alerts: save,
        ..Gates::READ_ONLY
    };
    let gate = mode.clone();
    let written = if matches!(
        mode.as_str(),
        "approved-inuse-listen" | "approved-inuse-measure"
    ) {
        original_slot
    } else {
        target
    };
    let (context, session) = open(gates, move |request| match request {
        None => true,
        Some(Request::Equalizer(report)) if !report.modifies() => true,
        Some(
            Request::BaseMajor
            | Request::BaseMinor
            | Request::HeadsetMajor
            | Request::HeadsetMinor
            | Request::Status
            | Request::Sidetone
            | Request::NoiseGate
            | Request::AlertVolume(_)
            | Request::Slider(_)
            | Request::DefaultBalance(_)
            | Request::MicEq(_),
        ) => true,
        Some(Request::Equalizer(EqReport::SetGains(n, _))) => {
            n == written && gate != "approved-save-check"
        }
        Some(Request::Equalizer(EqReport::Activate(n))) => {
            matches!(
                gate.as_str(),
                "approved-activate-edited" | "approved-inuse-listen" | "approved-inuse-measure"
            ) && (n == target || n == original_slot)
        }
        Some(Request::Equalizer(EqReport::Save)) => save,
        Some(Request::SetAlerts(_)) => gate == "approved-save-restore",
        Some(Request::SetSidetone(_)) => {
            matches!(
                gate.as_str(),
                "approved-inuse-measure" | "approved-save-restore"
            )
        }
        _ => false,
    });
    let session = RefCell::new(session);
    let query = |request| {
        session
            .borrow_mut()
            .transact(&context, gates, request, Instant::now(), Instant::now)
    };
    let read = || read_memory(&mut |request| query(request));
    let native = || read_known_native(&mut |request| query(request));
    let current = Cell::new(original_slot);
    let send = |report| -> Result<(), OperationError> {
        if query(Request::Equalizer(report))? != Reply::Equalizer(EqReply::Echo) {
            return Err(OperationError::Malformed);
        }
        if let EqReport::Activate(next) = report {
            await_active_slot(
                current.get(),
                next,
                || match query(Request::Equalizer(EqReport::ActiveSlot))? {
                    Reply::Equalizer(EqReply::Slot(n)) => Ok(n),
                    _ => Err(OperationError::Malformed),
                },
                || thread::sleep(Duration::from_millis(100)),
            )
            .map_err(|error| {
                eprintln!("Confirmação do slot após envio interrompida: {error:?}");
                OperationError::Partial
            })?;
            current.set(next);
        }
        Ok(())
    };
    let stable = || {
        let (eq, pairs) = (
            read().expect("leitura do EQ"),
            native().expect("pares nativos"),
        );
        assert_eq!(
            read().expect("segunda leitura do EQ"),
            eq,
            "leituras divergentes"
        );
        assert_eq!(
            native().expect("segunda leitura nativa"),
            pairs,
            "pares nativos divergentes"
        );
        (eq, pairs)
    };
    let set_alerts = |from: alloy_core::astro::NativePercent, to: u8| match session
        .borrow_mut()
        .confirm_native_change(
            &context,
            gates,
            NativeChange::Alerts(to),
            Some(NativeState::Alerts(from)),
            Instant::now,
        ) {
        Ok(NativeResult::Confirmed(_)) => {}
        result => panic!("alerta inconclusivo ou divergente; não repetir: {result:?}"),
    };
    let set_sidetone = |from: alloy_core::astro::NativePercent, to: u8| match session
        .borrow_mut()
        .confirm_native_change(
            &context,
            gates,
            NativeChange::Sidetone(to),
            Some(NativeState::Sidetone(from)),
            Instant::now,
        ) {
        Ok(NativeResult::Confirmed(_)) => {}
        result => panic!("sidetone inconclusivo ou divergente; não repetir: {result:?}"),
    };
    let firmware_ok = || {
        let firmware = read_firmware(&query).expect("firmware da base e do fone");
        assert!(
            validated(firmware),
            "firmware fora da evidência: {firmware:?}"
        );
        firmware
    };
    let cut = |source: &EqSlotValues| {
        let mut bands = *source.bands.as_array();
        let index = bands
            .iter()
            .position(|band| band.gain_db >= -1)
            .expect("nenhuma banda admite corte de 6 dB");
        let from = bands[index].gain_db;
        bands[index].gain_db = from - 6;
        let values = EqSlotValues {
            name: source.name.clone(),
            bands: EqBands::try_from(bands).expect("corte dentro dos limites"),
        };
        (index + 1, from, values)
    };

    let (first, first_native) = stable();
    assert_eq!(
        first.active_slot, original_slot,
        "slot em uso difere do autorizado"
    );
    let first_state = ref_state(&first, &first_native);
    println!("Estado inicial (privado): {first_state}");
    // Every writing mode needs a clean EQ; native pairs may be pending.
    let eq_clean = || {
        assert!(
            first.slots.iter().all(EqSlotBanks::active_matches_saved),
            "EQ com alterações não gravadas; cancelar"
        );
    };

    match mode.as_str() {
        "approved-inuse-gain" => {
            eq_clean();
            let index = usize::from(original_slot - 1);
            let source = first.slots[index].active.clone();
            let (band, from, values) = cut(&source);
            let hold = Duration::from_secs(
                std::env::var("ALLOY_ASTRO_REF_HOLD_SECS")
                    .ok()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(12u64)
                    .clamp(5, 60),
            );
            let started = Instant::now();
            let mut state = first.clone();
            for round in 1..=2 {
                state = verify_volatile(
                    &state,
                    &EqMemoryIntent::Apply {
                        slot: original_slot,
                        values: values.clone(),
                    },
                    read,
                    send,
                )
                .expect("corte inconclusivo; interromper e inspecionar, sem repetir o SET");
                assert_eq!(state.active_slot, original_slot);
                assert_eq!(state.slots[index].saved, first.slots[index].saved);
                ref_notify(&format!(
                    "[{:5.1} s] Rodada {round}: CORTE na banda {band} do slot {original_slot} em uso ({from} → {} dB).",
                    started.elapsed().as_secs_f32(),
                    from - 6
                ));
                thread::sleep(hold);
                state = verify_volatile(
                    &state,
                    &EqMemoryIntent::Apply {
                        slot: original_slot,
                        values: source.clone(),
                    },
                    read,
                    send,
                )
                .expect("restauração inconclusiva; interromper e inspecionar, sem repetir o SET");
                assert_eq!(state, first, "restauração divergiu do backup");
                ref_notify(&format!(
                    "[{:5.1} s] Rodada {round}: ORIGINAL restaurado ({from} dB).",
                    started.elapsed().as_secs_f32()
                ));
                if round == 1 {
                    thread::sleep(hold);
                }
            }
            assert_eq!(
                stable(),
                (first.clone(), first_native.clone()),
                "estado final divergiu"
            );
            println!("Escrita volátil no slot em uso confirmada e restaurada.");
        }
        "approved-inuse-listen" => {
            // Every band to -7 dB on the slot in use. `write`: no reactivation.
            // `reactivate`: through the other slot and back, then the original.
            eq_clean();
            assert_ne!(target, original_slot, "o slot de passagem deve ser outro");
            let variant = std::env::var("ALLOY_ASTRO_REF_LISTEN").expect("write ou reactivate");
            let index = usize::from(original_slot - 1);
            let source = first.slots[index].active.clone();
            let mut bands = *source.bands.as_array();
            for band in &mut bands {
                band.gain_db = -7;
            }
            let muffled = EqSlotValues {
                name: source.name.clone(),
                bands: EqBands::try_from(bands).expect("ganho dentro dos limites"),
            };
            let started = Instant::now();
            let say = |phase: &str| {
                ref_notify(&format!(
                    "[{:5.1} s] {phase}",
                    started.elapsed().as_secs_f32()
                ));
            };
            let mut state = verify_volatile(
                &first,
                &EqMemoryIntent::Apply {
                    slot: original_slot,
                    values: muffled.clone(),
                },
                read,
                send,
            )
            .expect("escrita inconclusiva; interromper e inspecionar, sem repetir o SET");
            say("Fase 1: todas as bandas do slot em uso em -7 dB (sem reativar).");
            thread::sleep(Duration::from_secs(15));
            if variant == "reactivate" {
                send(EqReport::Activate(target)).expect("ativação inconclusiva; interromper");
                say(&format!("Fase 2: slot {target} ativo."));
                thread::sleep(Duration::from_secs(8));
                send(EqReport::Activate(original_slot)).expect("retorno inconclusivo; interromper");
                let (back, _) = stable();
                assert_eq!(back, state, "edição não preservada ao voltar");
                say(&format!(
                    "Fase 3: de volta ao slot {original_slot} editado."
                ));
                thread::sleep(Duration::from_secs(15));
                state = back;
            }
            let restored = verify_volatile(
                &state,
                &EqMemoryIntent::Apply {
                    slot: original_slot,
                    values: source,
                },
                read,
                send,
            )
            .expect("restauração inconclusiva; interromper e inspecionar, sem repetir o SET");
            assert_eq!(restored, first, "restauração divergiu do backup");
            say(if variant == "reactivate" {
                "Fase 4: valores originais escritos no slot em uso (sem reativar)."
            } else {
                "Fase 2: valores originais escritos no slot em uso."
            });
            thread::sleep(Duration::from_secs(12));
            if variant == "reactivate" {
                send(EqReport::Activate(target)).expect("ativação inconclusiva; interromper");
                send(EqReport::Activate(original_slot)).expect("retorno inconclusivo; interromper");
                say(&format!(
                    "Fase 5: slot {original_slot} reativado com os valores originais."
                ));
            }
            assert_eq!(
                stable(),
                (first.clone(), first_native.clone()),
                "estado final divergiu"
            );
            println!("Escuta concluída; estado igual ao inicial.");
        }
        "approved-inuse-measure" => {
            // Acoustic loop through the headset microphone. Sidetone stays at 0
            // during the phases, then returns to its active value.
            eq_clean();
            assert_ne!(target, original_slot, "o slot de passagem deve ser outro");
            let index = usize::from(original_slot - 1);
            let source = first.slots[index].active.clone();
            let mut bands = *source.bands.as_array();
            for band in &mut bands {
                band.gain_db = -7;
            }
            let muffled = EqSlotValues {
                name: source.name.clone(),
                bands: EqBands::try_from(bands).expect("ganho dentro dos limites"),
            };
            let phase = Duration::from_secs(7);
            let mark = |label: &str| {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_millis();
                println!("MARCA {now} {label}");
                <std::io::Stdout as std::io::Write>::flush(&mut std::io::stdout()).ok();
            };
            let sidetone = first_native.sidetone;
            if sidetone.active != 0 {
                set_sidetone(sidetone, 0);
            }
            thread::sleep(Duration::from_secs(1));
            mark("P0 original");
            thread::sleep(phase);
            let edited = verify_volatile(
                &first,
                &EqMemoryIntent::Apply {
                    slot: original_slot,
                    values: muffled,
                },
                read,
                send,
            )
            .expect("escrita inconclusiva; interromper e inspecionar, sem repetir o SET");
            mark("P1 -7 dB sem reativar");
            thread::sleep(phase);
            send(EqReport::Activate(target)).expect("ativação inconclusiva; interromper");
            mark("P2 slot de passagem");
            thread::sleep(phase);
            send(EqReport::Activate(original_slot)).expect("retorno inconclusivo; interromper");
            let (back, _) = stable();
            assert_eq!(back, edited, "edição não preservada ao voltar");
            mark("P3 editado reativado");
            thread::sleep(phase);
            let restored = verify_volatile(
                &back,
                &EqMemoryIntent::Apply {
                    slot: original_slot,
                    values: source,
                },
                read,
                send,
            )
            .expect("restauração inconclusiva; interromper e inspecionar, sem repetir o SET");
            assert_eq!(restored, first, "restauração divergiu do backup");
            mark("P4 original sem reativar");
            thread::sleep(phase);
            send(EqReport::Activate(target)).expect("ativação inconclusiva; interromper");
            send(EqReport::Activate(original_slot)).expect("retorno inconclusivo; interromper");
            mark("P5 original reativado");
            thread::sleep(phase);
            mark("FIM");
            if sidetone.active != 0 {
                set_sidetone(
                    alloy_core::astro::NativePercent {
                        active: 0,
                        saved: sidetone.saved,
                    },
                    sidetone.active,
                );
            }
            assert_eq!(
                stable(),
                (first.clone(), first_native.clone()),
                "estado final divergiu"
            );
            println!("Medição concluída; estado igual ao inicial.");
        }
        "approved-activate-edited" => {
            eq_clean();
            assert_ne!(target, original_slot, "escolher um slot fora de uso");
            let index = usize::from(target - 1);
            let source = first.slots[index].active.clone();
            let (band, from, values) = cut(&source);
            let edited = verify_volatile(
                &first,
                &EqMemoryIntent::Apply {
                    slot: target,
                    values: values.clone(),
                },
                read,
                send,
            )
            .expect("edição inconclusiva; interromper e inspecionar, sem repetir o SET");
            println!(
                "Slot {target} editado sem gravar: banda {band} {from} → {} dB.",
                from - 6
            );
            send(EqReport::Activate(target)).expect("ativação inconclusiva; interromper");
            let (activated, _) = stable();
            println!(
                "Após ativar o slot {target}: em uso {}; edição no banco ativo: {}; gravado intacto: {}; diferenças: {:?}",
                activated.active_slot,
                activated.slots[index].active == values,
                activated.slots[index].saved == first.slots[index].saved,
                ref_diffs(
                    &ref_state(&edited, &first_native),
                    &ref_state(&activated, &first_native)
                )
            );
            send(EqReport::Activate(original_slot)).expect("retorno inconclusivo; interromper");
            let (back, _) = stable();
            println!(
                "Após voltar ao slot {original_slot}: em uso {}; edição no slot {target}: {}; diferenças: {:?}",
                back.active_slot,
                back.slots[index].active == values,
                ref_diffs(
                    &ref_state(&edited, &first_native),
                    &ref_state(&back, &first_native)
                )
            );
            let restored = if back == first {
                back
            } else {
                verify_volatile(
                    &back,
                    &EqMemoryIntent::Apply {
                        slot: target,
                        values: source,
                    },
                    read,
                    send,
                )
                .expect("restauração inconclusiva; interromper e inspecionar, sem repetir o SET")
            };
            assert_eq!(restored, first, "estado final divergiu do backup");
            assert_eq!(native().expect("pares nativos finais"), first_native);
            println!("Ativação com edição pendente medida e restaurada.");
        }
        "approved-save-scope" => {
            // Band 3 of the destination +1 dB. Native pairs already pending stay
            // as they are: they are the probe for the scope of SAVE_VALUES.
            let dir = ref_record_dir();
            assert!(
                ref_load(&dir, "1-backup.json").is_none(),
                "ensaio já iniciado; não repetir"
            );
            eq_clean();
            let firmware = firmware_ok();
            let index = usize::from(target - 1);
            let source = first.slots[index].active.clone();
            let mut bands = *source.bands.as_array();
            let from = bands[2].gain_db;
            let to = if from == 7 { 6 } else { from + 1 };
            bands[2].gain_db = to;
            let values = EqSlotValues {
                name: source.name.clone(),
                bands: EqBands::try_from(bands).expect("ganho dentro dos limites"),
            };
            ref_write(
                &dir,
                "1-backup.json",
                &serde_json::json!({
                    "estado": first_state, "firmware": format!("{firmware:?}"),
                    "slot": target, "slotEmUso": original_slot, "banda": 3,
                    "ganhoOriginal": from, "ganhoEnsaio": to,
                }),
            );
            let edited = verify_volatile(
                &first,
                &EqMemoryIntent::Apply {
                    slot: target,
                    values,
                },
                read,
                send,
            )
            .expect("edição inconclusiva; interromper e inspecionar, sem repetir o SET");
            let (candidate, candidate_native) = stable();
            assert_eq!(candidate, edited, "EQ do candidato divergiu");
            assert_eq!(
                candidate_native, first_native,
                "pares nativos mudaram na preparação"
            );
            let candidate_state = ref_state(&candidate, &candidate_native);
            ref_write(&dir, "2-candidato.json", &candidate_state);
            firmware_ok();
            assert_eq!(
                stable(),
                (candidate.clone(), candidate_native.clone()),
                "releitura final mudou"
            );
            ref_write(
                &dir,
                "3-envio-pendente.json",
                &serde_json::json!({ "comando": "0x61" }),
            );
            let started = Instant::now();
            let reply = query(Request::Equalizer(EqReport::Save));
            let elapsed = started.elapsed().as_millis();
            ref_write(
                &dir,
                "4-resposta.json",
                &serde_json::json!({ "resposta": format!("{reply:?}"), "ms": elapsed }),
            );
            println!("SAVE_VALUES: {reply:?} em {elapsed} ms");
            assert_eq!(
                reply,
                Ok(Reply::Equalizer(EqReply::Echo)),
                "resultado indeterminado; não repetir"
            );
            let after = (
                read().expect("EQ após gravar"),
                native().expect("nativos após gravar"),
            );
            let again = (
                read().expect("EQ após gravar"),
                native().expect("nativos após gravar"),
            );
            let after_state = ref_state(&after.0, &after.1);
            ref_write(&dir, "5-apos-gravar.json", &after_state);
            assert_eq!(after, again, "releituras após gravar divergiram");
            println!(
                "Slot {target} (em uso: {}) banda 3: ativo {} / gravado {}; antes {to} / {from}.",
                target == original_slot,
                after.0.slots[index].active.bands.as_array()[2].gain_db,
                after.0.slots[index].saved.bands.as_array()[2].gain_db
            );
            for (name, before, now) in [
                ("Sidetone", first_native.sidetone, after.1.sidetone),
                ("Alertas", first_native.alerts, after.1.alerts),
            ] {
                println!(
                    "{name}: ativo {} / gravado {}; antes {} / {}.",
                    now.active, now.saved, before.active, before.saved
                );
            }
            println!(
                "Diferenças em relação ao candidato: {:?}",
                ref_diffs(&candidate_state, &after_state)
            );
        }
        "approved-save-check" => {
            let dir = ref_record_dir();
            let firmware = read_firmware(&query).expect("firmware da base e do fone");
            println!("Firmware: {firmware:?}; validado: {}", validated(firmware));
            let label =
                std::env::var("ALLOY_ASTRO_REF_CHECK_LABEL").expect("rótulo da verificação");
            ref_write(&dir, &format!("verificacao-{label}.json"), &first_state);
            for (name, file) in [
                ("backup", "1-backup.json"),
                ("após gravar", "5-apos-gravar.json"),
                ("após restaurar", "8-apos-restaurar.json"),
            ] {
                if let Some(record) = ref_load(&dir, file) {
                    let reference = record.get("estado").cloned().unwrap_or(record);
                    println!(
                        "Comparação com {name}: {:?}",
                        ref_diffs(&reference, &first_state)
                    );
                }
            }
        }
        "approved-save-restore" => {
            // Back to the backup: saved banks first (one SAVE_VALUES only if
            // needed, with native actives equal to the saved backup values),
            // then the native actives that were pending before the bench.
            use alloy_core::astro::equalizer::save_preflight::KnownNativeBanks;
            let dir = ref_record_dir();
            assert!(
                ref_load(&dir, "8-apos-restaurar.json").is_none(),
                "restauração já feita"
            );
            let plan = ref_load(&dir, "1-backup.json").expect("backup do ensaio");
            let post = ref_load(&dir, "5-apos-gravar.json").expect("estado após gravar");
            assert_eq!(
                plan["slot"].as_u64(),
                Some(u64::from(target)),
                "slot difere do ensaio"
            );
            let since = ref_diffs(&post, &first_state);
            assert!(
                ref_only_active(&since),
                "banco gravado ou slot em uso mudou desde a gravação; inspecionar: {since:?}"
            );
            firmware_ok();
            let backup = plan["estado"].clone();
            let backup_native: KnownNativeBanks =
                serde_json::from_value(backup["native"].clone()).expect("pares nativos do backup");
            let index = usize::from(target - 1);
            let gain = i8::try_from(plan["ganhoOriginal"].as_i64().unwrap()).unwrap();
            let source = first.slots[index].active.clone();
            let mut bands = *source.bands.as_array();
            bands[2].gain_db = gain;
            let values = EqSlotValues {
                name: source.name.clone(),
                bands: EqBands::try_from(bands).expect("ganho dentro dos limites"),
            };
            if values != source {
                verify_volatile(
                    &first,
                    &EqMemoryIntent::Apply {
                        slot: target,
                        values,
                    },
                    read,
                    send,
                )
                .expect("restauração inconclusiva; interromper e inspecionar, sem repetir o SET");
            }
            let native_save = first_native.sidetone.saved != backup_native.sidetone.saved
                || first_native.alerts.saved != backup_native.alerts.saved;
            if native_save {
                if first_native.sidetone.active != backup_native.sidetone.saved {
                    set_sidetone(first_native.sidetone, backup_native.sidetone.saved);
                }
                if first_native.alerts.active != backup_native.alerts.saved {
                    set_alerts(first_native.alerts, backup_native.alerts.saved);
                }
            }
            let (candidate, candidate_native) = stable();
            let candidate_state = ref_state(&candidate, &candidate_native);
            let eq_diffs: Vec<_> = ref_diffs(&backup, &candidate_state)
                .into_iter()
                .filter(|diff| diff.starts_with("/eq/") || diff.starts_with("/payloads/"))
                .collect();
            let (active_left, saved_left): (Vec<_>, Vec<_>) = eq_diffs
                .into_iter()
                .partition(|diff| ref_only_active(std::slice::from_ref(diff)));
            assert!(
                active_left.is_empty(),
                "banco ativo ainda difere: {active_left:?}"
            );
            println!(
                "Gravado do EQ diferente do backup: {saved_left:?}; nativos a regravar: {native_save}"
            );
            if native_save || !saved_left.is_empty() {
                ref_write(&dir, "6-candidato-restauracao.json", &candidate_state);
                firmware_ok();
                assert_eq!(
                    stable(),
                    (candidate.clone(), candidate_native.clone()),
                    "releitura final mudou"
                );
                ref_write(
                    &dir,
                    "7-envio-pendente.json",
                    &serde_json::json!({ "comando": "0x61" }),
                );
                let started = Instant::now();
                let reply = query(Request::Equalizer(EqReport::Save));
                println!(
                    "SAVE_VALUES: {reply:?} em {} ms",
                    started.elapsed().as_millis()
                );
                assert_eq!(
                    reply,
                    Ok(Reply::Equalizer(EqReply::Echo)),
                    "resultado indeterminado; não repetir"
                );
                let (saved, saved_native) = stable();
                let saved_state = ref_state(&saved, &saved_native);
                ref_write(&dir, "7b-apos-gravar-restauracao.json", &saved_state);
                let left: Vec<_> = ref_diffs(&backup, &saved_state)
                    .into_iter()
                    .filter(|diff| !ref_only_active(std::slice::from_ref(diff)))
                    .collect();
                assert!(
                    left.is_empty(),
                    "gravado após restaurar difere do backup: {left:?}"
                );
            }
            let (_, now) = stable();
            if now.sidetone.active != backup_native.sidetone.active {
                set_sidetone(now.sidetone, backup_native.sidetone.active);
            }
            if now.alerts.active != backup_native.alerts.active {
                set_alerts(now.alerts, backup_native.alerts.active);
            }
            let (end, end_native) = stable();
            let end_state = ref_state(&end, &end_native);
            ref_write(&dir, "8-apos-restaurar.json", &end_state);
            let left = ref_diffs(&backup, &end_state);
            assert!(left.is_empty(), "estado final difere do backup: {left:?}");
            println!("Restauração concluída; estado igual ao backup.");
        }
        _ => unreachable!("modo filtrado"),
    }
}

// Clicks when the EQ of the slot in use changes. Run by
// diagnosticos/astro_eq_acustica/estalo.py, which plays a sound and asks what was heard.
// Volatile only: SAVE_VALUES, names and native settings are refused here and by the
// gates. `approved-comparar` starts with clean slots and returns to them;
// `approved-restaurar` returns the active bank to the saved one after an interruption.
#[test]
#[ignore = "Estalos do EQ: escreve bandas no slot em uso do ASTRO, sem gravar; exige autorização específica"]
fn authorized_astro_eq_clicks() {
    let mode = std::env::var("ALLOY_ASTRO_CLICK_BENCH").expect("modo específico obrigatório");
    assert!(["approved-comparar", "approved-restaurar"].contains(&mode.as_str()));
    let slot: u8 = std::env::var("ALLOY_ASTRO_EQ_ORIGINAL_SLOT")
        .ok()
        .and_then(|value| value.parse().ok())
        .filter(|slot| (1..=3).contains(slot))
        .expect("slot em uso, de 1 a 3");
    let gates = Gates {
        eq_volatile_bench: true,
        eq_activate_bench: true,
        ..Gates::READ_ONLY
    };
    let (context, mut session) = open(gates, move |request| {
        request.is_none_or(|request| click_bench_permits(slot, request))
    });
    click_bench(
        mode == "approved-restaurar",
        slot,
        &ref_record_dir(),
        |request| session.transact(&context, gates, request, Instant::now(), Instant::now),
        thread::sleep,
        || std::io::stdin().lines().next()?.ok(),
    );
}

fn click_bench_permits(slot: u8, request: Request) -> bool {
    match request {
        Request::Equalizer(
            EqReport::SetGains(n, _) | EqReport::SetBand(n, _) | EqReport::Activate(n),
        ) => n == slot,
        request => !request.modifies(),
    }
}

// `next` says how the preset is changed each time: "antes" or "novo". For canais.py
// (REF-047), "baixo" lowers the five bands of the slot to -7 dB, "volta" undoes it and
// "nada" takes as long without writing. Anything else, or the end of the input, returns
// the slot and finishes.
fn click_bench(
    restore: bool,
    slot: u8,
    records: &std::path::Path,
    query: impl FnMut(Request) -> Result<Reply, OperationError>,
    sleep: impl Fn(Duration),
    mut next: impl FnMut() -> Option<String>,
) {
    use std::cell::{Cell, RefCell};

    use super::a50_memory::{read_firmware, validated};
    use alloy_core::astro::{
        equalizer::{
            EqBand, EqBands, factory_presets,
            memory::{EqMemoryIntent, EqReply, await_active_slot, read_memory, verify_volatile},
        },
        transport::read_known_native,
    };

    let index = usize::from(slot - 1);
    let query = RefCell::new(query);
    let query = |request| (query.borrow_mut())(request);
    let read = || read_memory(&mut |request| query(request));
    let stable = || {
        let observe = || {
            (
                read().expect("leitura do EQ"),
                read_known_native(&mut |request| query(request)).expect("pares nativos"),
            )
        };
        let first = observe();
        assert_eq!(observe(), first, "leituras divergentes");
        first
    };
    // A closed terminal must not stop the bench before the slot is returned.
    let say = |line: &str| {
        let mut out = std::io::stdout();
        writeln!(out, "{line}").and_then(|()| out.flush()).ok();
    };
    let now = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis()
    };
    // The test harness leaves its own line open.
    say("");
    let label = RefCell::new(String::new());
    let current = Cell::new(slot);
    let send = |report| -> Result<(), OperationError> {
        let before = now();
        let reply = query(Request::Equalizer(report))?;
        say(&format!(
            "MARCA {before} {} {} | {report:?}",
            now(),
            label.borrow()
        ));
        if reply != Reply::Equalizer(EqReply::Echo) {
            return Err(OperationError::Malformed);
        }
        if let EqReport::Activate(next) = report {
            await_active_slot(
                current.get(),
                next,
                || match query(Request::Equalizer(EqReport::ActiveSlot))? {
                    Reply::Equalizer(EqReply::Slot(n)) => Ok(n),
                    _ => Err(OperationError::Malformed),
                },
                || sleep(Duration::from_millis(100)),
            )
            .map_err(|_| OperationError::Partial)?;
            current.set(next);
        }
        Ok(())
    };
    let pause = || sleep(Duration::from_millis(700));
    const STOP: &str = "resultado inconclusivo; não repetir, usar approved-restaurar";
    let intent = |state: &EqMemory, bands: EqBands| {
        let mut values = state.slots[index].active.clone();
        values.bands = bands;
        EqMemoryIntent::Apply { slot, values }
    };
    // As the application writes since this change.
    let apply = |state: &EqMemory, bands: EqBands, name: &str| {
        label.replace(name.into());
        let next = verify_volatile(state, &intent(state, bands), read, send).expect(STOP);
        pause();
        next
    };
    // Any report, with the readback the caller expects.
    let write = |state: &EqMemory, report, bands: EqBands| {
        send(report).expect(STOP);
        let mut next = state.clone();
        next.slots[index].active.bands = bands;
        assert_eq!(read().expect(STOP), next, "{STOP}");
        next
    };
    // As the application wrote before: gains, then each band, two readings between.
    let apply_before = |state: &EqMemory, bands: EqBands, name: &str| {
        label.replace(name.into());
        let mut state = state.clone();
        let mut mixed = *state.slots[index].active.bands.as_array();
        for (band, target) in mixed.iter_mut().zip(bands.as_array()) {
            band.gain_db = target.gain_db;
        }
        let gains = mixed.map(|band| band.gain_db);
        let set = |bands| EqBands::try_from(bands).expect("bandas válidas");
        state = write(&state, EqReport::SetGains(slot, gains), set(mixed));
        for (position, target) in bands.as_array().iter().enumerate() {
            if mixed[position] != *target {
                mixed[position] = *target;
                assert_eq!(read().expect(STOP), state, "{STOP}");
                state = write(&state, EqReport::SetBand(slot, *target), set(mixed));
            }
        }
        pause();
        state
    };
    let firmware = read_firmware(&query).expect("firmware da base e do fone");
    assert!(validated(firmware), "firmware fora da evidência");
    let (first, native) = stable();
    let saved = first.slots[index].saved.bands;

    if restore {
        // Only undoes the measurement that wrote this backup: apart from the slot in
        // use and its active bands, nothing may differ from it.
        let backup = ref_load(records, "backup.json").expect("backup da medição interrompida");
        let mut expected = first.clone();
        expected.active_slot = slot;
        expected.slots[index].active.bands = saved;
        let expected = ref_state(&expected, &native);
        for part in ["eq", "payloads"] {
            assert_eq!(
                expected[part], backup[part],
                "slots diferentes do backup; nada foi escrito"
            );
        }
        let mut state = first;
        if state.active_slot != slot {
            // The button of the headset may have left any slot in use.
            current.set(state.active_slot);
            label.replace("restaurar".into());
            send(EqReport::Activate(slot)).expect(STOP);
            pause();
            state = read().expect(STOP);
        }
        let state = apply(&state, saved, "restaurar");
        assert_eq!(stable(), (state.clone(), native), "{STOP}");
        assert!(state.slots.iter().all(EqSlotBanks::active_matches_saved));
        say("RESTAURADO: slots iguais aos gravados.");
        return;
    }

    assert_eq!(first.active_slot, slot, "slot em uso difere do autorizado");
    assert!(
        first.slots.iter().all(EqSlotBanks::active_matches_saved),
        "EQ com alterações não gravadas; cancelar"
    );
    ref_write(records, "backup.json", &ref_state(&first, &native));

    let presets = factory_presets();
    let (pro, kit) = (presets[1].bands, presets[4].bands);
    let mut state = apply(&first, pro, "preparo");
    loop {
        say("PRONTO");
        match next().as_deref() {
            Some("antes") => {
                state = apply_before(&state, kit, "antes");
                state = apply_before(&state, pro, "antes");
            }
            Some("novo") => {
                state = apply(&state, kit, "novo");
                state = apply(&state, pro, "novo");
            }
            Some("baixo") => {
                let low = pro.as_array().map(|band| EqBand {
                    gain_db: -7,
                    ..band
                });
                let low = EqBands::try_from(low).expect("bandas válidas");
                state = apply(&state, low, "baixo");
            }
            Some("volta") => state = apply(&state, pro, "volta"),
            Some("nada") => {
                assert_eq!(read().expect(STOP), state, "{STOP}");
                assert_eq!(read().expect(STOP), state, "{STOP}");
                pause();
            }
            _ => break,
        }
    }
    state = apply(&state, saved, "preparo");
    assert_eq!(stable(), (state, native.clone()), "{STOP}");
    assert_eq!(stable(), (first, native), "estado final divergiu");
    say("CONCLUIDO: slots iguais ao backup.");
}

#[test]
fn the_click_bench_restores_the_simulated_headset_and_recovers_after_an_interruption() {
    use super::a50_memory::save_tests::simulated_headset;

    let records = tempfile::tempdir().unwrap();
    let headset = simulated_headset();
    let before = headset.state();
    let slot = before.0.active_slot;
    let other = slot % 3 + 1;
    let run = |restore, records: &std::path::Path, mut lost: Option<usize>| {
        let mut writes = 0;
        let mut rounds = ["antes", "novo", "baixo", "volta", "nada", "novo", "antes"].into_iter();
        click_bench(
            restore,
            slot,
            records,
            |request| {
                assert!(click_bench_permits(slot, request), "{request:?}");
                writes += usize::from(request.modifies());
                if request.modifies() && lost == Some(writes) {
                    lost = None;
                    headset.answer(request)?;
                    return Err(OperationError::Timeout);
                }
                headset.answer(request)
            },
            |_| {},
            || rounds.next().map(String::from),
        );
    };
    run(false, records.path(), None);
    assert!(headset.state() == before);

    // Without the backup of this headset, restoring writes nothing.
    let refused = |records: &std::path::Path| {
        let edited = headset.state();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run(true, records, Some(1));
        }));
        assert!(result.is_err());
        assert!(headset.state() == edited);
    };

    for lost in [3, 20, 40] {
        let records = tempfile::tempdir().unwrap();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run(false, records.path(), Some(lost));
        }));
        assert!(result.is_err());
        assert!(headset.state() != before);
        let foreign = tempfile::tempdir().unwrap();
        refused(foreign.path());
        let mut backup = ref_load(records.path(), "backup.json").unwrap();
        let gain = &mut backup["eq"]["slots"][usize::from(slot - 1)]["saved"]["bands"][0]["gainDb"];
        *gain = (gain.as_i64().unwrap() - 1).into();
        ref_write(foreign.path(), "backup.json", &backup);
        refused(foreign.path());
        // The button may also have changed the slot in use.
        let button = Request::Equalizer(EqReport::Activate(other));
        headset.answer(button).unwrap();
        run(true, records.path(), None);
        assert!(headset.state() == before);
    }
}

// REF-012 and REF-016 (TESTING.md). Run by diagnosticos/astro_eq_acustica/slots.py.
// The session of the application reads the slots right after opening the device and
// activates another one right after reopening it, as when the window comes back.
// Only Activate is ever sent: bands, names, native settings and SAVE_VALUES are
// refused here and by the gates. `simulado` runs the same steps without a headset.
#[test]
#[ignore = "REFs 012 e 016: troca o slot em uso do ASTRO, sem gravar; exige autorização específica"]
fn authorized_astro_slot_reopen() {
    let mode = std::env::var("ALLOY_ASTRO_SLOT_BENCH").expect("modo específico obrigatório");
    let records = ref_record_dir();
    let next = || std::io::stdin().lines().next()?.ok();
    match mode.as_str() {
        "approved-trocar" => slot_bench(
            &records,
            || {
                let (context, mut session) = open(SLOT_BENCH_GATES, |request| {
                    request.is_none_or(slot_bench_permits)
                });
                let device = context.clone();
                let query = move |request| {
                    session.transact(
                        &device,
                        SLOT_BENCH_GATES,
                        request,
                        Instant::now(),
                        Instant::now,
                    )
                };
                (context, query)
            },
            None,
            next,
        ),
        "simulado" => {
            let headset = super::a50_memory::save_tests::simulated_headset();
            slot_bench(&records, || simulated_link(&headset), None, next);
        }
        _ => panic!("modo desconhecido"),
    }
}

/// The outputs of the headset, heard while the slot changes (REF-090).
struct SlotSound {
    published: Arc<std::sync::Mutex<crate::inventory::Published>>,
    context: Context,
}

impl SlotSound {
    /// Waits for the outputs and lets this process change their volumes.
    fn start(
        published: Arc<std::sync::Mutex<crate::inventory::Published>>,
        writer: crate::platform::linux::audio::writer::Sender,
        records: &std::path::Path,
    ) -> (Self, impl Drop) {
        let control = crate::inventory::release_volumes(
            &published,
            writer,
            // Next to the backup of the slots: an interrupted bench is undone from it.
            records.join("volume.json"),
        );
        let until = Instant::now() + Duration::from_secs(7);
        let context = loop {
            let state = published.lock().unwrap();
            let mut devices = state.audio_state().levels.into_iter().filter(|level| {
                level.route.role == alloy_core::AudioRole::GamePlayback
                    && level.writable
                    && level.route.channels.is_some()
            });
            if let Some(level) = devices.next()
                && !state.awaits_recovery()
            {
                break Context {
                    device: level.id,
                    usb_generation: level.generation,
                    hid_generation: 1,
                };
            }
            drop(state);
            assert!(Instant::now() < until, "saída Game do A50 não encontrada");
            thread::sleep(Duration::from_millis(40));
        };
        (Self { published, context }, control)
    }

    fn game(&self) -> Option<f64> {
        let audio = self.published.lock().unwrap().audio_state();
        let level = audio.levels.iter().find(|level| {
            level.id == self.context.device
                && level.route.role == alloy_core::AudioRole::GamePlayback
        })?;
        Some(alloy_core::astro::audio::peak(
            level.route.channels.as_ref()?,
        ))
    }

    /// The volume once two readings agree: the return takes a moment after the switch.
    fn settled(&self) -> String {
        let mut last = None;
        for _ in 0..20 {
            let now = self.game();
            if now.is_some() && now == last {
                break;
            }
            last = now;
            thread::sleep(Duration::from_millis(200));
        }
        last.map_or_else(|| "ausente".into(), |gain| format!("{:.1}%", gain * 100.0))
    }
}

// REF-090 (TESTING.md). Run by diagnosticos/astro_eq_acustica/troca.py. The same switch
// with and without the silence of the application. Only Activate is sent to the headset,
// and the volume of the Game output on the computer goes down and back.
#[test]
#[ignore = "REF-090: troca o slot em uso e baixa o volume Game; exige autorização específica"]
fn authorized_astro_slot_clicks() {
    use crate::{inventory::Inventory, platform::linux::audio::reconnect_bench::isolated_base};

    let mode = std::env::var("ALLOY_ASTRO_SWITCH_BENCH").expect("modo específico obrigatório");
    let records = ref_record_dir();
    let next = || std::io::stdin().lines().next()?.ok();
    match mode.as_str() {
        "approved-comparar" | "approved-volume" => {
            assert_ne!(rustix::process::geteuid().as_raw(), 0);
            let inventory = Inventory::new(None, true, None);
            let writer = inventory.audio_writer().expect("observador indisponível");
            let (sound, _control) = SlotSound::start(inventory.published(), writer, &records);
            if mode == "approved-volume" {
                println!("\nVOLUME {}", sound.settled());
                return;
            }
            slot_bench(
                &records,
                || {
                    let (context, mut session) = open(SLOT_BENCH_GATES, |request| {
                        request.is_none_or(slot_bench_permits)
                    });
                    let device = context.clone();
                    let query = move |request| {
                        session.transact(
                            &device,
                            SLOT_BENCH_GATES,
                            request,
                            Instant::now(),
                            Instant::now,
                        )
                    };
                    (context, query)
                },
                Some(&sound),
                next,
            );
        }
        // A headset and a base that do not exist, over the isolated PipeWire.
        "ensaio" => {
            let headset = super::a50_memory::save_tests::simulated_headset();
            let base = isolated_base();
            let (sound, _control) =
                SlotSound::start(base.published.clone(), base.observer.writer(), &records);
            slot_bench(&records, || simulated_link(&headset), Some(&sound), next);
        }
        _ => panic!("modo desconhecido"),
    }
}

/// The volume that a cut-off switch left low returns from its record, over the real
/// identity of a PipeWire node.
#[test]
#[ignore = "requer o ambiente isolado de diagnosticos/astro-reconexao/ensaio.sh"]
fn isolated_volume_left_low_is_given_back() {
    use crate::platform::linux::audio::{
        reconnect_bench::isolated_base, write_props::Effect, writer::AudioTarget,
    };
    use alloy_core::{AudioRole, astro::audio::RouteReading};

    let records = tempfile::tempdir().unwrap();
    let file = records.path().join("volume.json");
    let base = isolated_base();
    let (sound, control) = SlotSound::start(
        base.published.clone(),
        base.observer.writer(),
        records.path(),
    );
    let original = sound.settled();
    let quiet = {
        let state = base.published.lock().unwrap();
        state.quiet_game(&sound.context.device, sound.context.usb_generation)
    }
    .unwrap();
    assert!(quiet.wait());
    assert_eq!(sound.game(), Some(0.0));
    let record = std::fs::read(&file).expect("registro do volume");
    drop(quiet);
    drop(control);
    assert_eq!(sound.settled(), original);
    assert!(!file.exists());

    // What a killed process leaves: the output at zero and the record.
    let level = base.published.lock().unwrap().audio_state().levels;
    let level = level
        .iter()
        .find(|level| level.route.role == AudioRole::GamePlayback)
        .unwrap();
    let observed = RouteReading {
        instance: level.route.instance,
        revision: level.route.revision,
        gains: level.route.channels.clone().unwrap(),
        muted: level.route.muted.unwrap(),
    };
    let silence = vec![0.0; observed.gains.len()];
    let target = AudioTarget {
        id: level.id.clone(),
        generation: level.generation,
        role: AudioRole::GamePlayback,
        observed,
        last_nonzero: None,
        require_idle: false,
    };
    let deadline = Instant::now() + Duration::from_millis(500);
    let writer = base.observer.writer();
    writer
        .set(target, Effect::Gains(silence), deadline, || true)
        .unwrap();
    assert_eq!(sound.game(), Some(0.0));
    std::fs::write(&file, record).unwrap();
    // The balances of the first control are gone with its process.
    base.published.lock().unwrap().forget_balances();
    let (sound, _control) = SlotSound::start(
        base.published.clone(),
        base.observer.writer(),
        records.path(),
    );
    assert_eq!(sound.settled(), original);
    assert!(!file.exists());
}

const SLOT_BENCH_GATES: Gates = Gates {
    eq_activate_bench: true,
    eq_volatile_bench: true,
    ..Gates::READ_ONLY
};

fn slot_bench_permits(request: Request) -> bool {
    matches!(request, Request::Equalizer(EqReport::Activate(1..=3))) || !request.modifies()
}

fn simulated_link(
    headset: &super::a50_memory::save_tests::SimulatedHeadset,
) -> (
    Context,
    impl FnMut(Request) -> Result<Reply, OperationError> + '_,
) {
    let context = Context {
        device: alloy_core::DeviceId::from_verified_key("bench").unwrap(),
        usb_generation: 1,
        hid_generation: 1,
    };
    let query = |request| {
        assert!(slot_bench_permits(request), "{request:?}");
        headset.answer(request)
    };
    (context, query)
}

// `next` asks for "trocar" (reopen and activate at once) or "conflito" (another program
// changes the slot while the session is away; the activation must be refused). With
// `sound`, "comum" and "silenciar" (REF-090) activate without reopening, as a click in the
// page does; the second one silences Game. Anything else, or the end of the input,
// returns the slot and finishes.
fn slot_bench<Q: FnMut(Request) -> Result<Reply, OperationError>>(
    records: &std::path::Path,
    mut connect: impl FnMut() -> (Context, Q),
    sound: Option<&SlotSound>,
    mut next: impl FnMut() -> Option<String>,
) {
    use std::cell::{Cell, RefCell};

    use super::{
        a50_backup::test_dir,
        a50_memory::{MemoryRequest, MemorySession, read_firmware, validated},
        a50_quiet::SwitchQuiet,
    };
    use alloy_core::{
        Availability,
        astro::{
            equalizer::memory::{
                EqMemoryIntent, EqMemorySnapshot, EqPhysicalIntent, EqReply, await_active_slot,
                read_memory, verify_volatile,
            },
            transport::read_known_native,
        },
    };

    const STOP: &str = "resultado inconclusivo; não repetir, usar estalo.py --restaurar";
    // A closed terminal must not stop the bench before the slot is returned.
    let say = |line: &str| {
        let mut out = std::io::stdout();
        writeln!(out, "{line}").and_then(|()| out.flush()).ok();
    };
    // The test harness leaves its own line open.
    say("");
    let (context, link) = connect();
    let link = RefCell::new(Some(link));
    let sent = Cell::new(0);
    let quiet = RefCell::new(None::<SwitchQuiet>);
    // Volume of Game when the last activation left.
    let heard = Cell::new(None);
    let query = |request: Request| {
        let send = |request: Request| {
            sent.set(sent.get() + usize::from(request.modifies()));
            if let (Some(sound), Request::Equalizer(EqReport::Activate(_))) = (sound, request) {
                heard.set(sound.game());
            }
            (link.borrow_mut().as_mut().expect("conexão aberta"))(request)
        };
        match quiet.borrow_mut().as_mut() {
            Some(quiet) => quiet.around(request, send),
            None => send(request),
        }
    };
    // The previous handle is closed first, as the worker does.
    let mut reopen = || {
        link.replace(None);
        let (again, query) = connect();
        assert_eq!(again, context, "{STOP}");
        link.replace(Some(query));
    };
    let stable = || {
        let observe = || {
            (
                read_memory(&mut |request| query(request)).expect(STOP),
                read_known_native(&mut |request| query(request)).expect(STOP),
            )
        };
        let first = observe();
        assert_eq!(observe(), first, "leituras divergentes; {STOP}");
        first
    };
    // Outside the session under test: another program, or the return at the end.
    let activate = |state: &EqMemory, target: u8| {
        let send = |report| {
            if query(Request::Equalizer(report))? != Reply::Equalizer(EqReply::Echo) {
                return Err(OperationError::Malformed);
            }
            await_active_slot(
                state.active_slot,
                target,
                || match query(Request::Equalizer(EqReport::ActiveSlot))? {
                    Reply::Equalizer(EqReply::Slot(n)) => Ok(n),
                    _ => Err(OperationError::Malformed),
                },
                || thread::sleep(Duration::from_millis(100)),
            )
            .map_err(|_| OperationError::Partial)
        };
        let intent = EqMemoryIntent::Activate { slot: target };
        let read = || read_memory(&mut |request| query(request));
        verify_volatile(state, &intent, read, send).expect(STOP)
    };

    assert!(
        validated(read_firmware(&query).expect("firmware da base e do fone")),
        "firmware fora da evidência"
    );
    let (first, native) = stable();
    let slot = first.active_slot;
    assert!(
        first.slots.iter().all(EqSlotBanks::active_matches_saved),
        "EQ com alterações não gravadas; cancelar"
    );
    let backup = ref_state(&first, &native);
    ref_write(records, "backup.json", &backup);
    let own = records.join("sessao");
    std::fs::create_dir(&own).expect("registros da sessão");
    let own = test_dir(&own);

    let mut session = MemorySession::default();
    session.firmware_lock.0 = true;
    let run = |session: &mut MemorySession,
               request|
     -> (Result<EqMemorySnapshot, OperationError>, u128) {
        let started = Instant::now();
        let result = session.run(request, SLOT_BENCH_GATES, Some(&own), &context, query);
        let elapsed = started.elapsed().as_millis();
        (
            result.map(|()| session.snapshot(Availability::Available, SLOT_BENCH_GATES)),
            elapsed,
        )
    };

    reopen();
    let (read, elapsed) = run(&mut session, MemoryRequest::Read);
    let mut failure = match &read {
        Ok(snapshot) if snapshot.memory.as_ref() == Some(&first) => {
            say(&format!("LEITURA {elapsed} ms"));
            None
        }
        _ => Some("a leitura ao abrir não trouxe os slots".to_owned()),
    };
    let mut revision = read.ok().and_then(|snapshot| snapshot.revision);
    let mut current = slot;
    while failure.is_none() {
        say("PRONTO");
        let command = next();
        let (conflict, silent) = match (command.as_deref(), sound) {
            (Some("trocar"), _) => (false, None),
            (Some("conflito"), _) => (true, None),
            (Some("comum"), Some(_)) => (false, Some(false)),
            (Some("silenciar"), Some(_)) => (false, Some(true)),
            _ => break,
        };
        if silent.is_none() {
            // The window was hidden and came back: the reading loses its authority.
            reopen();
            session.invalidate();
        }
        let volume = sound.map(SlotSound::settled);
        if silent == Some(true) {
            let sound = sound.expect("saídas de som");
            quiet.replace(Some(SwitchQuiet::new(&sound.published, &sound.context)));
        }
        let mut target = current % 3 + 1;
        if conflict {
            let state = read_memory(&mut |request| query(request)).expect(STOP);
            activate(&state, target);
            current = target;
            target = current % 3 + 1;
        }
        let before = sent.get();
        let change = MemoryRequest::Change {
            revision: revision.expect("revisão da leitura"),
            intent: EqPhysicalIntent::Activate { slot: target },
        };
        let (result, elapsed) = run(&mut session, change);
        let writes = sent.get() - before;
        quiet.replace(None);
        if let (Some(sound), Some(silent)) = (sound, silent) {
            let back = sound.settled();
            if Some(&back) != volume.as_ref() || (heard.get() == Some(0.0)) != silent {
                failure = Some(format!(
                    "volume Game {volume:?}, {:?} na troca e {back} depois",
                    heard.get()
                ));
            }
        }
        match result {
            Ok(snapshot)
                if !conflict
                    && writes == 1
                    && snapshot.memory.as_ref().map(|memory| memory.active_slot)
                        == Some(target) =>
            {
                say(&format!("TROCA {current} -> {target} em {elapsed} ms"));
                current = target;
                revision = snapshot.revision;
            }
            Err(OperationError::Stale) if conflict && writes == 0 => {
                say("CONFLITO recusado, nada enviado");
                match run(&mut session, MemoryRequest::Read).0 {
                    Ok(snapshot) => revision = snapshot.revision,
                    Err(error) => failure = Some(format!("leitura após o conflito: {error:?}")),
                }
            }
            result => {
                let error = result.err();
                failure = Some(format!(
                    "{} para o slot {target}: erro {error:?}, {writes} comando(s) enviado(s)",
                    command.unwrap_or_default()
                ));
            }
        }
    }

    // Anything but the slot in use was changed by something else: nothing is written.
    let now = read_memory(&mut |request| query(request)).expect(STOP);
    let mut expected = first.clone();
    expected.active_slot = now.active_slot;
    assert_eq!(
        now, expected,
        "slots diferentes do backup; nada foi escrito"
    );
    if now.active_slot != slot {
        activate(&now, slot);
    }
    let last = stable();
    ref_write(records, "final.json", &ref_state(&last.0, &last.1));
    assert_eq!(last, (first, native), "estado final difere do backup");
    say("CONCLUIDO: slots e ajustes iguais ao backup.");
    if let Some(failure) = failure {
        say(&format!("FALHOU: {failure}"));
        panic!("{failure}");
    }
}

#[test]
fn the_slot_bench_returns_the_slot_at_the_end_and_after_an_interruption() {
    use super::a50_memory::save_tests::simulated_headset;

    let script = ["trocar", "trocar", "conflito", "trocar", "trocar"];
    for commands in 0..=script.len() {
        let headset = simulated_headset();
        let before = headset.state();
        let records = tempfile::tempdir().unwrap();
        // The input ends early, as with Ctrl+C or a closed terminal.
        let mut input = script[..commands].iter().map(ToString::to_string);
        slot_bench(
            records.path(),
            || simulated_link(&headset),
            None,
            || input.next(),
        );
        assert!(headset.state() == before);
        assert_eq!(
            ref_load(records.path(), "final.json"),
            ref_load(records.path(), "backup.json")
        );
    }
}

#[test]
fn a_slot_bench_cut_off_is_undone_by_the_restore_of_the_click_bench() {
    use super::a50_memory::save_tests::simulated_headset;

    let headset = simulated_headset();
    let before = headset.state();
    let slot = before.0.active_slot;
    let records = tempfile::tempdir().unwrap();
    let mut input = ["trocar"].into_iter();
    let cut = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        slot_bench(
            records.path(),
            || simulated_link(&headset),
            None,
            || Some(input.next().expect("processo encerrado").into()),
        );
    }));
    assert!(cut.is_err());
    assert_ne!(headset.state().0.active_slot, slot);
    click_bench(
        true,
        slot,
        records.path(),
        |request| headset.answer(request),
        |_| {},
        || None,
    );
    assert!(headset.state() == before);
}
