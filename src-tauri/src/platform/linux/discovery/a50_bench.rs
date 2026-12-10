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
