//! The handover of the automations Machine (ADR 0276), over every short
//! history and over generated ones: selections, messages lost, late and twice,
//! runs, confirmations, crashes, and the user's word that a Machine won't come
//! back. No clock, task or sleep, only the pure rules and the list's merge.
//!
//! A history fails with its seed, so it can be run again alone.

use std::collections::{BTreeSet, HashSet};

use ensemblr_core::EnvironmentId;
use ensemblr_core::fleet::automations::{
    Pick, joined, may_fire, select, selected, stopped, stopping,
};
use ensemblr_core::fleet::{FleetList, FleetMember, MachineKey};
use ensemblr_fleet::{merge, remove};

use crate::common::Rng;

/// The Machines a history plays with.
const MACHINES: usize = 4;

/// The histories of each generated test.
const HISTORIES: u64 = 20_000;

/// The steps of one history.
const STEPS: usize = 60;

/// The Machines that act in the exhaustive search.
const ACTING: usize = 3;

/// The acts of the longest history the exhaustive search plays. Seven is what
/// two conflicting moves and both confirmations take.
const DEPTH: usize = 7;

/// The picks a Machine has heard of, each with the Machine it names: what
/// its list's history holds, not only the highest the list still shows.
type Known = BTreeSet<(MachineKey, Pick)>;

/// What a Machine holds, sends and merges.
#[derive(Clone, Default)]
struct Held {
    /// Its Fleet's list; empty outside any Fleet.
    list: FleetList,
    /// Every selection its list has ever taken in.
    known: Known,
}

/// One Machine of a history.
#[derive(Clone, Default)]
struct Machine {
    /// Its list.
    held: Held,
    /// It has tried to reach its Fleet since it started.
    asked: bool,
    /// What it held when the run it has going was admitted.
    run: Option<Held>,
}

/// A list in flight.
#[derive(Clone)]
struct Message {
    /// Who sent it.
    from: usize,
    /// Who receives it.
    to: usize,
    /// What the sender held when it sent it.
    held: Held,
    /// The receiver answers with its own.
    wants_answer: bool,
}

/// One history's state.
#[derive(Clone)]
struct World {
    /// The Machines.
    machines: [Machine; MACHINES],
    /// The messages in flight; one may stay after it is delivered, and so
    /// arrive again, late.
    bag: Vec<Message>,
    /// The stops the user wrote for a Machine that didn't.
    forced: BTreeSet<(MachineKey, Pick)>,
    /// The Machines the user removed.
    removed: BTreeSet<MachineKey>,
}

/// What may happen in a history.
#[derive(Clone, Copy)]
struct Allowed {
    /// The user gives a Machine up or removes one.
    force: bool,
}

/// The key of Machine `at`.
fn key(at: usize) -> MachineKey {
    MachineKey([u8::try_from(at).unwrap_or(u8::MAX); 32])
}

/// One step of a written or searched history.
#[derive(Clone, Copy)]
enum Act {
    /// Machine `.0` selects Machine `.1`.
    Select(usize, usize),
    /// Machine `.0`'s list reaches `.1`, and no answer comes back.
    Merge(usize, usize),
    /// Machine `.0` sends its list to `.1`, which answers: two messages.
    Exchange(usize, usize),
    /// Machine `.0` asks its Fleet and starts, if it may.
    Start(usize),
    /// Machine `.0`'s run ends and it confirms what it owes.
    Stop(usize),
}

/// Machine `at`'s entry in a list.
fn member(at: usize) -> FleetMember {
    FleetMember {
        key: key(at),
        environment: format!("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d{at:02x}")
            .parse::<EnvironmentId>()
            .expect("an id"),
        name: at.to_string(),
        added_by: key(0),
        revision: 0,
        addresses: Vec::new(),
        hostnames: Vec::new(),
        port: 7362,
    }
}

impl Held {
    /// The list of the first `members` Machines, with nothing selected.
    fn fleet(members: usize) -> Self {
        Self {
            list: FleetList {
                members: (0..members).map(|at| (key(at), member(at))).collect(),
                ..FleetList::default()
            },
            known: Known::new(),
        }
    }

    /// This, with what `other` holds merged in.
    fn merged(&self, other: &Self) -> Self {
        Self {
            list: merge(&self.list, &other.list),
            known: self.known.union(&other.known).copied().collect(),
        }
    }

    /// This, with `target` selected by `by`, when `by` may ask for it.
    fn selecting(&self, target: MachineKey, by: MachineKey) -> Self {
        if !self.list.members.contains_key(&by) || !self.list.members.contains_key(&target) {
            return self.clone();
        }
        let list = select(&self.list, &[], Some(target), by)
            .expect("a member selection without pickup sources must be valid");
        let mut known = self.known.clone();
        if let Some(duty) = list.automations.get(target) {
            known.insert((target, duty.picked));
        }
        Self { list, known }
    }

    /// The pick `machine` still has to stop for, as this list has it.
    fn owed(&self, machine: MachineKey) -> Option<Pick> {
        stopping(&self.list)
            .into_iter()
            .find(|(owing, _)| *owing == machine)
            .map(|(_, pick)| pick)
    }
}

impl World {
    /// The first `members` Machines in one Fleet, the others outside it.
    fn new(members: usize) -> Self {
        let fleet = Held::fleet(members);
        Self {
            machines: std::array::from_fn(|at| Machine {
                held: if at < members {
                    fleet.clone()
                } else {
                    Held::default()
                },
                asked: false,
                run: None,
            }),
            bag: Vec::new(),
            forced: BTreeSet::new(),
            removed: BTreeSet::new(),
        }
    }

    /// The first selection, of Machine 0, reaching every member.
    fn selected_everywhere(mut self) -> Self {
        let first = self.machines[0].held.selecting(key(0), key(0));
        for machine in &mut self.machines {
            if !machine.held.list.members.is_empty() {
                machine.held = first.clone();
            }
        }
        self
    }

    /// Whether Machine `at` may start a run now.
    fn may(&self, at: usize, asked: bool) -> bool {
        may_fire(
            &self.machines[at].held.list,
            None,
            Some(key(at)),
            asked,
            &BTreeSet::new(),
        )
        .is_ok()
    }

    /// Starts a run on Machine `at`, if the rule lets it.
    fn start(&mut self, at: usize) {
        if self.machines[at].run.is_none() && self.may(at, self.machines[at].asked) {
            self.machines[at].run = Some(self.machines[at].held.clone());
        }
    }

    /// Machine `at` confirms what it owes, once nothing of its own runs.
    fn confirm(&mut self, at: usize) {
        let held = &self.machines[at].held;
        if self.machines[at].run.is_none()
            && let Some(pick) = held.owed(key(at))
        {
            self.machines[at].held.list = stopped(&held.list, None, key(at), pick);
        }
    }

    /// Machine `from` puts its list on the way to Machine `to`.
    fn send(&mut self, from: usize, to: usize) {
        self.bag.push(Message {
            from,
            to,
            held: self.machines[from].held.clone(),
            wants_answer: true,
        });
    }

    /// Delivers message `index`, keeping it to arrive again when `again`.
    fn deliver(&mut self, index: usize, again: bool) {
        let message = &self.bag[index];
        let (from, to, wants_answer) = (message.from, message.to, message.wants_answer);
        self.machines[to].held = self.machines[to].held.merged(&message.held);
        if !again {
            self.bag.swap_remove(index);
        }
        if wants_answer {
            self.bag.push(Message {
                from: to,
                to: from,
                held: self.machines[to].held.clone(),
                wants_answer: false,
            });
        }
    }

    /// Machine `from` sends its list to `to`, which answers, with nothing in
    /// between.
    fn exchange(&mut self, from: usize, to: usize) {
        self.send(from, to);
        self.deliver(self.bag.len() - 1, false);
        self.deliver(self.bag.len() - 1, false);
    }

    /// Plays `act`.
    fn apply(&mut self, act: Act) {
        match act {
            Act::Select(by, target) => {
                self.machines[by].held = self.machines[by].held.selecting(key(target), key(by));
            }
            Act::Merge(from, to) => {
                self.machines[to].held = self.machines[to].held.merged(&self.machines[from].held);
            }
            Act::Exchange(from, to) => self.exchange(from, to),
            Act::Start(at) => {
                self.machines[at].asked = true;
                self.start(at);
            }
            Act::Stop(at) => {
                self.machines[at].run = None;
                self.confirm(at);
            }
        }
    }

    /// What tells this state from another for what may happen next: each
    /// Machine's duties and whether it has a run going.
    fn state(&self) -> String {
        let machines = self
            .machines
            .each_ref()
            .map(|machine| (&machine.held.list.automations, machine.run.is_some()));
        format!("{machines:?}")
    }

    /// Machine `by` gives up one of the Machines its list waits for.
    fn give_up(&mut self, by: usize, rng: &mut Rng) {
        let owed: Vec<_> = stopping(&self.machines[by].held.list)
            .into_iter()
            .filter(|(machine, _)| *machine != key(by))
            .collect();
        if owed.is_empty() || !self.machines[by].held.list.members.contains_key(&key(by)) {
            return;
        }
        let (machine, pick) = owed[rng.index(owed.len())];
        let list = stopped(&self.machines[by].held.list, None, machine, pick);
        self.machines[by].held.list = list;
        self.forced.insert((machine, pick));
    }

    /// Machine `by` removes Machine `of` from the Fleet.
    fn remove(&mut self, by: usize, of: usize) {
        let list = &self.machines[by].held.list;
        if by == of || !list.members.contains_key(&key(by)) || !list.members.contains_key(&key(of))
        {
            return;
        }
        self.machines[by].held.list = remove(list, key(of), key(by));
        self.removed.insert(key(of));
    }

    /// Machine `at`, outside any Fleet, joins the one member `of` is in.
    fn join(&mut self, at: usize, of: usize) {
        let host = &self.machines[of].held;
        if !self.machines[at].held.list.members.is_empty() || host.list.members.is_empty() {
            return;
        }
        let mut entered = self.machines[at].held.merged(host);
        entered.list.members.insert(key(at), member(at));
        entered.list = joined(&entered.list, key(at));
        self.machines[at].held = entered;
    }

    /// One step chosen at random.
    fn step(&mut self, allowed: Allowed, rng: &mut Rng) {
        let (at, other) = (rng.index(MACHINES), rng.index(MACHINES));
        match rng.below(if allowed.force { 19 } else { 16 }) {
            0 => self.machines[at].held = self.machines[at].held.selecting(key(other), key(at)),
            1 | 2 if at != other => self.send(at, other),
            3..=5 if !self.bag.is_empty() => {
                let index = rng.index(self.bag.len());
                self.deliver(index, rng.below(4) == 0);
            }
            6 if !self.bag.is_empty() => {
                self.bag.swap_remove(rng.index(self.bag.len()));
            }
            7 | 8 => self.start(at),
            9 => self.machines[at].run = None,
            10 => self.confirm(at),
            11 => {
                self.machines[at].run = None;
                self.machines[at].asked = false;
            }
            12 => self.machines[at].asked = true,
            13..=15 if at != other => self.exchange(at, other),
            16 => self.give_up(at, rng),
            17 => self.remove(at, other),
            18 => self.join(at, other),
            _ => {}
        }
    }

    /// The Machines that have a run going or could start one once they asked,
    /// each with the list that let it.
    fn live(&self) -> Vec<(MachineKey, &Held)> {
        (0..MACHINES)
            .filter_map(|at| {
                let machine = &self.machines[at];
                machine
                    .run
                    .as_ref()
                    .or_else(|| self.may(at, true).then_some(&machine.held))
                    .map(|held| (key(at), held))
            })
            .collect()
    }

    /// Whether the user wrote a stop for `machine` that covers `pick`.
    fn forced_over(&self, machine: MachineKey, pick: Pick) -> bool {
        self.forced
            .iter()
            .any(|(forced, stop)| *forced == machine && *stop >= pick)
    }

    /// Whether one of the stated limits lets `one` and `other` both be live.
    /// Each names the Machines and picks of this pair: a removed one of the
    /// two; a given-up one of the two; the Machine of the last selection both
    /// lists heard of, given up or removed, so that its stop proves nothing;
    /// or two that had heard of no selection in common, neither of whose lists
    /// still waited for the other (Machines that haven't met run by
    /// themselves, and finish what was running when they meet).
    fn stated_limit(&self, one: (MachineKey, &Held), other: (MachineKey, &Held)) -> bool {
        let gone = |(machine, held): (MachineKey, &Held)| {
            self.removed.contains(&machine)
                || held
                    .list
                    .automations
                    .get(machine)
                    .is_some_and(|duty| self.forced_over(machine, duty.picked))
        };
        if gone(one) || gone(other) {
            return true;
        }
        let common = one
            .1
            .known
            .intersection(&other.1.known)
            .max_by_key(|(machine, pick)| (*pick, *machine));
        match common {
            Some((machine, pick)) => {
                self.removed.contains(machine) || self.forced_over(*machine, *pick)
            }
            None => one.1.owed(other.0).is_none() && other.1.owed(one.0).is_none(),
        }
    }

    /// The live pairs no stated limit covers.
    fn breaches(&self) -> Vec<(MachineKey, MachineKey)> {
        let live = self.live();
        live.iter()
            .enumerate()
            .flat_map(|(index, one)| live.iter().skip(index + 1).map(move |other| (*one, *other)))
            .filter(|(one, other)| !self.stated_limit(*one, *other))
            .map(|(one, other)| (one.0, other.0))
            .collect()
    }

    /// Ends every run, lets every list reach every member and every member
    /// confirm, until nothing moves. A removed Machine's list is merged too:
    /// a removal only it had heard of is one the user makes again.
    fn settle(&mut self) {
        let members: Vec<usize> = (0..MACHINES)
            .filter(|at| {
                !self.removed.contains(&key(*at))
                    && !self.machines[*at].held.list.members.is_empty()
            })
            .collect();
        for _ in 0..MACHINES {
            let all = self
                .machines
                .iter()
                .fold(Held::default(), |held, machine| held.merged(&machine.held));
            for &at in &members {
                self.machines[at] = Machine {
                    held: all.clone(),
                    asked: true,
                    run: None,
                };
                self.confirm(at);
            }
        }
    }
}

/// How the histories of the last test begin: a Fleet that heard its first
/// selection, one where each Machine selects before it hears of another, or
/// three members and a Machine that may join.
fn beginning(rng: &mut Rng) -> World {
    match rng.below(3) {
        0 => World::new(MACHINES).selected_everywhere(),
        1 => World::new(MACHINES),
        _ => World::new(MACHINES - 1).selected_everywhere(),
    }
}

/// The acts of the exhaustive search: the first selected Machine moves the
/// selection, another takes it, each gets one list or confirms. An exchange is
/// two of these, and the generated histories cover the other selections and
/// the runs.
fn acts() -> Vec<Act> {
    (0..ACTING)
        .flat_map(|at| {
            let towards = (0..ACTING).flat_map(move |other| {
                let merge = (at != other).then_some(Act::Merge(at, other));
                let select = (at == other || at == 0).then_some(Act::Select(at, other));
                merge.into_iter().chain(select)
            });
            towards.chain([Act::Stop(at)])
        })
        .collect()
}

/// Plays every history of up to [`DEPTH`] acts over a Fleet of [`ACTING`]
/// Machines that selected the first, each state once.
fn every_short_history_leaves_at_most_one() {
    let start = World::new(ACTING).selected_everywhere();
    let acts = acts();
    let mut seen = HashSet::from([start.state()]);
    let mut layer = vec![start];
    for depth in 1..=DEPTH {
        let mut next = Vec::new();
        for world in &layer {
            for act in &acts {
                let mut world = world.clone();
                world.apply(*act);
                if !seen.insert(world.state()) {
                    continue;
                }
                let live: Vec<_> = (0..ACTING).filter(|at| world.may(*at, true)).collect();
                assert!(live.len() <= 1, "after {depth} acts: {live:?}");
                next.push(world);
            }
        }
        layer = next;
    }
}

#[test]
fn no_two_machines_may_ever_run() {
    every_short_history_leaves_at_most_one();
    for seed in 1..=HISTORIES {
        let mut rng = Rng(seed);
        let mut world = World::new(MACHINES).selected_everywhere();
        for step in 0..STEPS {
            world.step(Allowed { force: false }, &mut rng);
            let live: Vec<_> = world
                .live()
                .into_iter()
                .map(|(machine, _)| machine)
                .collect();
            assert!(live.len() <= 1, "seed {seed}, step {step}: {live:?}");
        }
    }
}

/// Plays `script` over a Fleet that selected Machine 0, which has a run going,
/// with the connection lost after `messages` of its messages. Returns how many
/// messages the whole script has.
///
/// # Panics
///
/// When two Machines are live after a step.
fn play(name: &str, script: &[Act], messages: usize) -> usize {
    let mut world = World::new(MACHINES).selected_everywhere();
    world.machines[0].asked = true;
    world.start(0);
    let mut sent = 0;
    for (step, act) in script.iter().enumerate() {
        match *act {
            Act::Exchange(from, to) => {
                world.send(from, to);
                while !world.bag.is_empty() {
                    if sent < messages {
                        world.deliver(0, false);
                    } else {
                        world.bag.clear();
                    }
                    sent += 1;
                }
            }
            act => world.apply(act),
        }
        let live: Vec<_> = world
            .live()
            .into_iter()
            .map(|(machine, _)| machine)
            .collect();
        assert!(
            live.len() <= 1,
            "{name} cut after {messages} messages, step {step}: {live:?}"
        );
    }
    sent
}

#[test]
fn a_cut_at_every_step_of_a_move_leaves_at_most_one() {
    use Act::{Exchange, Select, Start, Stop};

    let scripts: [(&str, &[Act]); 4] = [
        (
            "a move",
            &[
                Select(1, 1),
                Start(1),
                Exchange(1, 0),
                Start(1),
                Stop(0),
                Exchange(0, 1),
                Start(1),
                Start(0),
            ],
        ),
        (
            "a chain with the first Machine out of reach",
            &[
                Select(1, 1),
                Exchange(1, 2),
                Select(2, 2),
                Exchange(2, 1),
                Stop(1),
                Exchange(1, 2),
                Start(2),
                Start(1),
                Exchange(2, 0),
                Stop(0),
                Exchange(0, 2),
                Start(2),
                Start(0),
            ],
        ),
        (
            "there and back",
            &[
                Select(1, 1),
                Exchange(1, 0),
                Start(1),
                Select(0, 0),
                Start(0),
                Stop(1),
                Exchange(0, 1),
                Stop(1),
                Exchange(1, 0),
                Start(0),
                Start(1),
            ],
        ),
        (
            "two moves that conflict",
            &[
                Select(1, 1),
                Select(2, 2),
                Start(1),
                Start(2),
                Exchange(1, 0),
                Stop(0),
                Exchange(0, 1),
                Start(1),
                Exchange(2, 0),
                Stop(0),
                Exchange(0, 2),
                Start(2),
                Stop(1),
                Exchange(1, 2),
                Start(2),
                Start(1),
            ],
        ),
    ];
    for (name, script) in scripts {
        let whole = play(name, script, usize::MAX);
        for messages in 0..whole {
            play(name, script, messages);
        }
    }
}

#[test]
fn only_the_stated_limits_let_two_run() {
    let mut overlaps = 0_u64;
    for seed in 1..=HISTORIES {
        let mut rng = Rng(seed);
        let mut world = beginning(&mut rng);
        for step in 0..STEPS {
            world.step(Allowed { force: true }, &mut rng);
            overlaps += u64::from(world.live().len() > 1);
            let breaches = world.breaches();
            assert!(
                breaches.is_empty(),
                "seed {seed}, step {step}: {breaches:?}"
            );
        }
    }
    assert!(overlaps > 0, "the histories never reach a stated limit");
}

/// Verifies every history settles after all runs end and lists meet.
#[test]
fn every_history_settles() {
    for seed in 1..=HISTORIES {
        let mut rng = Rng(seed);
        let mut world = beginning(&mut rng);
        for _ in 0..STEPS {
            world.step(Allowed { force: true }, &mut rng);
        }
        world.settle();
        for at in 0..MACHINES {
            let list = &world.machines[at].held.list;
            if world.removed.contains(&key(at)) || list.members.is_empty() {
                continue;
            }
            assert_eq!(stopping(list), [], "seed {seed}: Machine {at} still waits");
            if selected(list) == Some(key(at)) {
                assert_eq!(
                    may_fire(list, None, Some(key(at)), true, &BTreeSet::new()),
                    Ok(()),
                    "seed {seed}: the selected Machine is held"
                );
            }
        }
    }
}
