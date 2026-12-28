//! Gate C/D bench, compiled only into the opted-in Linux tests.

use std::{
    io::Write,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use crate::inventory::Inventory;
use alloy_core::{
    AudioRole, DeviceModel,
    astro::audio::{
        BalanceSession, COALESCE_INTERVAL, PairOutcome, PairRoute, PairWriter, RouteReading,
        apply_pair, mix_gains, peak, same_gains,
    },
};

use super::{
    write_props::Effect,
    writer::{AudioPair, AudioTarget, Sender},
};

fn find(inventory: &Inventory, role: AudioRole) -> Option<AudioTarget> {
    let state = inventory.snapshot();
    let mut devices = state.devices.iter().filter(|item| {
        item.model == DeviceModel::AstroA50Gen4PcXbox
            && item.recognition == alloy_core::Recognition::Recognized
            && item.connection == alloy_core::ConnectionState::Connected
    });
    let device = devices.next()?;
    if devices.next().is_some() {
        return None;
    }
    let levels = inventory.audio().levels;
    let reading = levels.iter().find(|reading| {
        reading.id == device.id
            && reading.generation == device.generation
            && reading.route.role == role
    })?;
    let route = &reading.route;
    Some(AudioTarget {
        id: device.id.clone(),
        generation: device.generation,
        role,
        observed: RouteReading {
            instance: route.instance,
            revision: route.revision,
            gains: route.channels.clone()?,
            muted: route.muted?,
        },
        last_nonzero: reading.last_nonzero.clone(),
        require_idle: true,
    })
}

fn ready(inventory: &Inventory, role: AudioRole) -> AudioTarget {
    let deadline = Instant::now() + Duration::from_secs(7);
    let mut stable = None::<(AudioTarget, Instant)>;
    loop {
        if let Some(target) = find(inventory, role) {
            if let Some((expected, since)) = &stable
                && target.id == expected.id
                && target.generation == expected.generation
                && target.observed == expected.observed
            {
                if since.elapsed() >= Duration::from_millis(200) {
                    return target;
                }
            } else {
                stable = Some((target, Instant::now()));
            }
        } else {
            stable = None;
        }
        assert!(
            Instant::now() < deadline,
            "rota verificada sem leitura estável: {role:?}"
        );
        thread::sleep(Duration::from_millis(40));
    }
}

fn reversible(
    inventory: &Inventory,
    sender: &Sender,
    before: AudioTarget,
    peer: Option<AudioTarget>,
    change: Effect,
    restore: Effect,
) {
    println!(
        "Estado inicial {:?}: ganhos {:?}, mute {}",
        before.role, before.observed.gains, before.observed.muted
    );
    let started = Instant::now();
    let changed = sender
        .set_checked(
            before.clone(),
            peer.clone(),
            change.clone(),
            started + Duration::from_millis(500),
            || true,
        )
        .expect(
            "escrita não confirmada; interromper e verificar estado local antes de nova intenção",
        );
    let change_ms = started.elapsed().as_millis();
    let after = find(inventory, before.role).expect("contexto ausente depois da alteração");
    assert_eq!(after.id, before.id);
    assert_eq!(after.generation, before.generation);
    assert_eq!(
        after.observed, changed,
        "alteração externa; restauração bloqueada"
    );
    let started = Instant::now();
    let recovered = sender
        .set_checked(
            after,
            peer,
            restore,
            started + Duration::from_millis(500),
            || true,
        )
        .expect("restauração não confirmada; não repetir");
    assert!(change.confirmed(&before.observed, &changed));
    assert_eq!(recovered.instance, before.observed.instance);
    assert_eq!(recovered.muted, before.observed.muted);
    assert!(same_gains(&recovered.gains, &before.observed.gains));
    println!(
        "{:?}: confirmação em {change_ms} ms, restauração em {} ms, {} canais, mute e ganho originais confirmados",
        before.role,
        started.elapsed().as_millis(),
        recovered.gains.len()
    );
}

fn lower_one_point(before: &AudioTarget) -> Effect {
    let maximum = peak(&before.observed.gains);
    assert!(
        (0.10..=1.0).contains(&maximum),
        "ganho original fora da faixa segura de ensaio"
    );
    let ratio = (maximum - 0.01) / maximum;
    Effect::Gains(
        before
            .observed
            .gains
            .iter()
            .map(|gain| gain * ratio)
            .collect(),
    )
}

#[test]
#[ignore = "Gate C: modifica ganho físico de Game e Chat temporariamente"]
fn authorized_astro_pipewire_outputs() {
    assert_eq!(
        std::env::var("ALLOY_ASTRO_PIPEWIRE_BENCH").as_deref(),
        Ok("approved-c")
    );
    assert_ne!(rustix::process::geteuid().as_raw(), 0);
    let inventory = Inventory::new(None, true, None);
    let sender = inventory.audio_writer().expect("observador indisponível");
    ready(&inventory, AudioRole::GamePlayback);
    ready(&inventory, AudioRole::ChatPlayback);
    for (selected, other) in [
        (AudioRole::GamePlayback, AudioRole::ChatPlayback),
        (AudioRole::ChatPlayback, AudioRole::GamePlayback),
    ] {
        let before = find(&inventory, selected).unwrap();
        let untouched = find(&inventory, other).unwrap();
        reversible(
            &inventory,
            &sender,
            before.clone(),
            Some(untouched.clone()),
            lower_one_point(&before),
            Effect::Gains(before.observed.gains),
        );
        assert_eq!(
            find(&inventory, other).unwrap().observed,
            untouched.observed
        );
    }
}

#[test]
#[ignore = "Gate E: move o balanço físico em ±1 e restaura os ganhos originais"]
fn authorized_astro_pipewire_balance() {
    assert_eq!(
        std::env::var("ALLOY_ASTRO_PIPEWIRE_BENCH").as_deref(),
        Ok("approved-e")
    );
    assert_ne!(rustix::process::geteuid().as_raw(), 0);
    let inventory = Inventory::new(None, true, None);
    let sender = inventory.audio_writer().expect("observador indisponível");
    let targets = [
        ready(&inventory, AudioRole::GamePlayback),
        ready(&inventory, AudioRole::ChatPlayback),
    ];
    let original = targets.clone().map(|target| target.observed);
    assert!(
        original
            .iter()
            .all(|route| { route.gains.len() == 2 && (peak(&route.gains) - 1.0).abs() < 0.000_05 })
    );
    let mut bridge = AudioPair {
        sender: &sender,
        targets,
        observe: &|| inventory.audio(),
        permit: Arc::new(|| true),
    };
    let mut confirmed = original.clone();
    for position in [-1, 0, 1, 0] {
        let expected = mix_gains(&original[0].gains, &original[1].gains, position).unwrap();
        let started = Instant::now();
        let PairOutcome::Confirmed(readback) =
            apply_pair(&mut bridge, &confirmed, &expected, started)
        else {
            panic!("balanço sem confirmação em {position}; interromper sem repetição");
        };
        for index in 0..2 {
            assert_eq!(original[index].instance, readback[index].instance);
            assert_eq!(original[index].muted, readback[index].muted);
            assert!(same_gains(&expected[index], &readback[index].gains));
        }
        confirmed = readback;
        println!(
            "Balanço {position}: Game {:?}, Chat {:?}, confirmação em {} ms",
            confirmed[0].gains,
            confirmed[1].gains,
            started.elapsed().as_millis()
        );
    }
    assert!(confirmed.iter().zip(&original).all(|(actual, original)| {
        same_gains(&actual.gains, &original.gains) && actual.muted == original.muted
    }));
}

// Whole range of the balance (REF-018), run by diagnosticos/astro_eq_acustica/canais.py,
// which plays a sound on each route and asks what is heard. Only PipeWire gains change,
// never above the original ones, and they return to them at the end.
#[test]
#[ignore = "REF-018: percorre todo o balanço físico e restaura os ganhos originais; exige autorização específica"]
fn authorized_astro_pipewire_balance_range() {
    assert_eq!(
        std::env::var("ALLOY_ASTRO_PIPEWIRE_BENCH").as_deref(),
        Ok("approved-balance-range")
    );
    assert_ne!(rustix::process::geteuid().as_raw(), 0);
    let inventory = Inventory::new(None, true, None);
    let sender = inventory.audio_writer().expect("observador indisponível");
    let targets = [AudioRole::GamePlayback, AudioRole::ChatPlayback].map(|role| AudioTarget {
        // As in the application: both routes are playing.
        require_idle: false,
        ..ready(&inventory, role)
    });
    let original = targets.clone().map(|target| target.observed);
    balance_range(
        &mut AudioPair {
            sender: &sender,
            targets,
            observe: &|| inventory.audio(),
            permit: Arc::new(|| true),
        },
        &original,
        thread::sleep,
        || std::io::stdin().lines().next()?.ok(),
    );
}

fn say(line: &str) {
    let mut out = std::io::stdout();
    writeln!(out, "{line}").and_then(|()| out.flush()).ok();
}

// After an interruption, each route still at a gain this bench wrote returns to its
// original one. A gain changed elsewhere stays, and does not hold the other route.
fn give_back(
    writer: &mut impl PairWriter,
    original: &[RouteReading; 2],
    written: &[&[Vec<f64>; 2]],
    sleep: impl Fn(Duration),
    say: impl Fn(&str),
) {
    let deadline = || Instant::now() + Duration::from_millis(500);
    for (index, (route, name)) in [(PairRoute::Game, "Game"), (PairRoute::Chat, "Chat")]
        .into_iter()
        .enumerate()
    {
        // An unanswered write drops the reading, which takes a moment to return.
        let mut live = writer.read_pair(deadline());
        for _ in 0..30 {
            if live.is_ok() {
                break;
            }
            sleep(Duration::from_millis(100));
            live = writer.read_pair(deadline());
        }
        let start = &original[index].gains;
        let state = match live {
            Err(_) => "NÃO devolvido: a saída ficou sem leitura",
            Ok(live) if same_gains(&live[index].gains, start) => "igual ao do início",
            Ok(live)
                if written
                    .iter()
                    .any(|gains| same_gains(&live[index].gains, &gains[index])) =>
            {
                match writer.write_gain(route, &live, start, deadline()) {
                    Ok(end) if same_gains(&end.gains, start) => "devolvido ao do início",
                    _ => "NÃO devolvido: a escrita não foi confirmada",
                }
            }
            Ok(_) => "mudado por outro programa durante o teste; ficou como ele deixou",
        };
        say(&format!("VOLUMES {name}: {state}."));
    }
}

// `next` asks for the whole range, "percorrer", or for one end, "jogo" or "chat".
// Anything else, or the end of the input, returns the gains and finishes.
fn balance_range(
    writer: &mut impl PairWriter,
    original: &[RouteReading; 2],
    sleep: impl Fn(Duration),
    mut next: impl FnMut() -> Option<String>,
) {
    // The test harness leaves its own line open.
    say("");
    say(&format!("ORIGINAL: {original:?}"));
    say(&format!(
        "VOLUMES do início, na escala do Alloy: Game {:.0}%, Chat {:.0}%.",
        peak(&original[0].gains) * 100.0,
        peak(&original[1].gains) * 100.0
    ));
    assert!(
        original
            .iter()
            .all(|route| !route.muted && (0.10..=1.0).contains(&peak(&route.gains))),
        "volumes fora da faixa do ensaio, de 10% a 100% e sem mudo; nada foi alterado"
    );
    let mut session = BalanceSession::new(original.clone());
    let references = session.references.clone();
    let mut slowest = Duration::ZERO;
    let mut go = |session: &mut BalanceSession, position: i16| {
        let previous = session.confirmed.clone().map(|route| route.gains);
        let targets = mix_gains(&references[0], &references[1], position).unwrap();
        let started = Instant::now();
        let outcome = apply_pair(writer, &session.confirmed, &targets, started);
        slowest = slowest.max(started.elapsed());
        let PairOutcome::Confirmed(confirmed) = outcome else {
            say(&format!("SEM CONFIRMAÇÃO em {position}: {outcome:?}"));
            give_back(writer, original, &[&targets, &previous], &sleep, say);
            panic!("balanço sem confirmação em {position}; não repetir");
        };
        session.confirm(position, references.clone(), confirmed);
        // The own change, once settled, must not look like an external one.
        sleep(if position % 100 == 0 {
            Duration::from_secs(1)
        } else {
            COALESCE_INTERVAL
        });
        if let Ok(live) = writer.read_pair(Instant::now() + Duration::from_millis(500)) {
            session.observe(live);
        }
        if session.position != f64::from(position) || session.reset_external {
            say(&format!(
                "MUDOU depois de confirmar {position}: {session:?}"
            ));
            give_back(writer, original, &[&targets, &previous], &sleep, say);
            panic!("o volume mudou depois da confirmação em {position}; não repetir");
        }
    };
    loop {
        say("PRONTO");
        match next().as_deref() {
            // As a drag: one position every 50 ms, through both ends and back.
            Some("percorrer") => {
                let there = (5..=100).step_by(5);
                let across = (-100..=95).rev().step_by(5);
                let home = (-95..=0).step_by(5);
                for position in there.chain(across).chain(home) {
                    go(&mut session, position);
                }
            }
            Some("jogo") => go(&mut session, -100),
            Some("chat") => go(&mut session, 100),
            _ => break,
        }
    }
    go(&mut session, 0);
    for (end, start) in session.confirmed.iter().zip(original) {
        assert!(same_gains(&end.gains, &start.gains) && end.muted == start.muted);
    }
    say(&format!(
        "CONCLUIDO: volumes iguais aos do início; confirmação mais lenta em {} ms.",
        slowest.as_millis()
    ));
}

#[test]
fn the_balance_range_bench_returns_the_gains_even_when_a_write_is_lost() {
    use alloy_core::astro::audio::WriteError;
    use std::cell::Cell;

    struct Fake<'a> {
        live: [RouteReading; 2],
        writes: usize,
        /// Applied without an answer, as a readback that never arrives.
        lost: Option<usize>,
        /// The same write also meets another program changing the volume.
        external: bool,
        ends: Vec<[f64; 2]>,
        /// Another program changes this route before the next reading.
        intruder: &'a Cell<Option<usize>>,
        /// Readings that fail after the lost write.
        blind: usize,
    }
    impl PairWriter for Fake<'_> {
        fn read_pair(&mut self, _: Instant) -> Result<[RouteReading; 2], WriteError> {
            if let Some(index) = self.intruder.take() {
                self.live[index].gains = vec![0.33; 2];
                self.live[index].revision += 1;
            }
            if self.lost.is_some_and(|lost| self.writes >= lost) && self.blind > 0 {
                self.blind -= 1;
                return Err(WriteError::Conflict);
            }
            Ok(self.live.clone())
        }
        fn write_gain(
            &mut self,
            route: PairRoute,
            expected: &[RouteReading; 2],
            gains: &[f64],
            _: Instant,
        ) -> Result<RouteReading, WriteError> {
            assert_eq!(self.live, *expected);
            self.writes += 1;
            let index = usize::from(route == PairRoute::Chat);
            self.live[index].gains = gains.to_vec();
            self.live[index].revision += 1;
            self.ends
                .push([peak(&self.live[0].gains), peak(&self.live[1].gains)]);
            if self.lost == Some(self.writes) {
                if self.external {
                    self.live[index].gains = vec![0.33; 2];
                }
                return Err(WriteError::Timeout);
            }
            Ok(self.live[index].clone())
        }
    }
    let original = [(1, 0.8), (2, 0.6)].map(|(instance, gain)| RouteReading {
        instance,
        revision: 1,
        gains: vec![gain, gain / 2.0],
        muted: false,
    });
    // `during` is the request, or the pause, in which another program changes a route.
    let run = |lost, external, during: Option<(&str, usize)>, pause: Option<usize>| {
        let intruder = Cell::new(None);
        let pauses = Cell::new(0);
        let mut fake = Fake {
            live: original.clone(),
            writes: 0,
            lost,
            external,
            ends: Vec::new(),
            intruder: &intruder,
            blind: 2,
        };
        let mut asked = ["percorrer", "chat", "jogo"].into_iter();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            balance_range(
                &mut fake,
                &original,
                |_| {
                    pauses.set(pauses.get() + 1);
                    if pause == Some(pauses.get()) {
                        intruder.set(Some(1));
                    }
                },
                || {
                    let next = asked.next();
                    if let Some((request, route)) = during
                        && next == Some(request)
                    {
                        intruder.set(Some(route));
                    }
                    next.map(String::from)
                },
            );
        }));
        let same = [0, 1].map(|i| same_gains(&fake.live[i].gains, &original[i].gains));
        (result.is_ok(), same, fake.live.clone(), fake.ends)
    };
    let (finished, same, _, ends) = run(None, false, None, None);
    assert!(finished && same == [true; 2]);
    assert!(ends.contains(&[0.0, 0.6]) && ends.contains(&[0.8, 0.0]));
    assert!(ends.iter().all(|[game, chat]| *game <= 0.8 && *chat <= 0.6));
    // Someone else changed one volume: it stays, and the other one still returns.
    let one_left = |same: [bool; 2], live: &[RouteReading; 2]| {
        let changed = usize::from(same[0]);
        assert!(same[1 - changed] && !same[changed]);
        assert_eq!(live[changed].gains, [0.33; 2]);
    };
    for lost in [1, 20, 50] {
        let (finished, same, ..) = run(Some(lost), false, None, None);
        assert!(!finished && same == [true; 2], "escrita {lost}");
        let (finished, same, live, _) = run(Some(lost), true, None, None);
        assert!(!finished);
        one_left(same, &live);
    }
    // During the question at the Chat end, with Game silent: either volume.
    for route in [0, 1] {
        let (finished, same, live, _) = run(None, false, Some(("jogo", route)), None);
        assert!(!finished);
        one_left(same, &live);
    }
    // After a confirmation, with Game silent (20) and halfway (10).
    for pause in [10, 20] {
        let (finished, same, live, _) = run(None, false, None, Some(pause));
        assert!(!finished);
        one_left(same, &live);
    }
}

#[test]
#[ignore = "Gate D: altera ganho e mute da fonte física, sem captura"]
fn authorized_astro_pipewire_microphone() {
    assert_eq!(
        std::env::var("ALLOY_ASTRO_PIPEWIRE_BENCH").as_deref(),
        Ok("approved-d")
    );
    assert_ne!(rustix::process::geteuid().as_raw(), 0);
    let inventory = Inventory::new(None, true, None);
    let sender = inventory.audio_writer().expect("observador indisponível");
    let source = ready(&inventory, AudioRole::Microphone);
    let before_mute = source.observed.muted;
    assert!(
        source.observed.gains.len() == 1
            && (source.observed.gains[0] - 1.0).abs() < 0.000_05
            && !before_mute,
        "Gate D requer fonte mono em 100% e mute desligado"
    );
    reversible(
        &inventory,
        &sender,
        source.clone(),
        None,
        lower_one_point(&source),
        Effect::Gains(source.observed.gains),
    );
    let source = find(&inventory, AudioRole::Microphone).unwrap();
    assert_eq!(source.observed.muted, before_mute);
    reversible(
        &inventory,
        &sender,
        source,
        None,
        Effect::MicMute(!before_mute),
        Effect::MicMute(before_mute),
    );
}

#[test]
#[ignore = "Restauração do Gate D: requer autorização própria para o estado observado"]
fn authorized_astro_restore_mic() {
    assert_eq!(
        std::env::var("ALLOY_ASTRO_PIPEWIRE_BENCH").as_deref(),
        Ok("approved-r")
    );
    assert_ne!(rustix::process::geteuid().as_raw(), 0);
    let inventory = Inventory::new(None, true, None);
    let sender = inventory.audio_writer().expect("observador indisponível");
    let before = ready(&inventory, AudioRole::Microphone);
    assert!(
        before.observed.gains.len() == 1
            && (before.observed.gains[0] - 0.99).abs() < 0.000_05
            && !before.observed.muted,
        "a autorização só vale para a fonte ainda em 99%, mono e com mute desligado"
    );
    let readback = sender
        .set(
            before,
            Effect::Gains(vec![1.0]),
            Instant::now() + Duration::from_millis(500),
            || true,
        )
        .expect("restauração sem confirmação; não repetir");
    assert!(same_gains(&[1.0], &readback.gains) && !readback.muted);
    assert_eq!(
        find(&inventory, AudioRole::Microphone).unwrap().observed,
        readback
    );
    println!("Restauração confirmada no microfone ASTRO, ganho unitário e mute original.");
}
