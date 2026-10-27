//! Concierge Skills as the store projects them (ADR 0090).

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of this module"
)]
mod common;

use common::{deliver, store, store_at};
use concierge_core::{Skill, SkillName};
use concierge_event::{Event, SkillEvent};
use concierge_store::{Reader, SkillEntry};

fn skill(name: &str, body: &str) -> Skill {
    Skill::parse(format!(
        "---\nname: {name}\ndescription: Does {name}\n---\n{body}\n"
    ))
    .unwrap()
}

fn skill_name(name: &str) -> SkillName {
    SkillName::new(name).unwrap()
}

fn saved(name: &str, body: &str) -> Event {
    Event::Skill(SkillEvent::Saved(skill(name, body)))
}

fn enabled(name: &str, enabled: bool) -> Event {
    Event::Skill(SkillEvent::Enabled {
        skill: skill_name(name),
        enabled,
    })
}

fn deleted(name: &str) -> Event {
    Event::Skill(SkillEvent::Deleted {
        skill: skill_name(name),
    })
}

fn entry(name: &str, body: &str, enabled: bool) -> SkillEntry {
    SkillEntry {
        skill: skill(name, body),
        enabled,
    }
}

fn skills(reader: &Reader) -> Vec<SkillEntry> {
    reader.skills().unwrap()
}

#[test]
fn a_saved_skill_is_listed_by_name_and_starts_turned_on() {
    let (_directory, mut store, _) = store();

    store
        .append_all([saved("zebra", "z"), saved("alpha", "a")])
        .unwrap();

    let reader = store.reader().unwrap();
    assert_eq!(
        skills(&reader),
        [entry("alpha", "a", true), entry("zebra", "z", true)]
    );
    assert_eq!(
        reader.skill(&skill_name("alpha")).unwrap(),
        Some(entry("alpha", "a", true))
    );
    assert_eq!(reader.skill(&skill_name("missing")).unwrap(), None);
}

#[test]
fn saving_a_skill_again_replaces_its_text_and_keeps_its_flag() {
    let (_directory, mut store, _) = store();

    store
        .append_all([
            saved("alpha", "old"),
            enabled("alpha", false),
            saved("alpha", "new"),
        ])
        .unwrap();

    assert_eq!(
        skills(&store.reader().unwrap()),
        [entry("alpha", "new", false)]
    );
}

#[test]
fn turning_a_skill_off_and_on_sets_its_flag() {
    let (_directory, mut store, _) = store();
    store.append(saved("alpha", "a")).unwrap();

    store.append(enabled("alpha", false)).unwrap();
    assert_eq!(
        skills(&store.reader().unwrap()),
        [entry("alpha", "a", false)]
    );

    store.append(enabled("alpha", true)).unwrap();
    assert_eq!(
        skills(&store.reader().unwrap()),
        [entry("alpha", "a", true)]
    );
}

#[test]
fn a_deleted_skill_is_gone_and_can_be_made_again() {
    let (_directory, mut store, _) = store();
    store
        .append_all([saved("alpha", "a"), enabled("alpha", false)])
        .unwrap();

    store.append(deleted("alpha")).unwrap();
    assert_eq!(skills(&store.reader().unwrap()), []);

    store.append(saved("alpha", "again")).unwrap();
    assert_eq!(
        skills(&store.reader().unwrap()),
        [entry("alpha", "again", true)]
    );
}

#[test]
fn turning_on_or_deleting_a_skill_that_does_not_exist_changes_nothing() {
    let (_directory, mut store, _) = store();

    store
        .append_all([enabled("ghost", false), deleted("ghost")])
        .unwrap();
    assert_eq!(skills(&store.reader().unwrap()), []);

    // The flag of a missing Skill isn't kept for a Skill saved later.
    store.append(saved("ghost", "boo")).unwrap();
    assert_eq!(
        skills(&store.reader().unwrap()),
        [entry("ghost", "boo", true)]
    );
}

#[test]
fn skills_survive_a_rebuild_of_the_projections() {
    let (_directory, mut store, _) = store();
    store
        .append_all([
            saved("alpha", "a"),
            saved("beta", "b"),
            enabled("beta", false),
            deleted("alpha"),
        ])
        .unwrap();

    store.rebuild_projections().unwrap();

    assert_eq!(
        skills(&store.reader().unwrap()),
        [entry("beta", "b", false)]
    );
}

#[test]
fn skill_events_from_two_machines_converge_whatever_order_they_arrive_in() {
    let (_a, mut a, clock_a) = store_at(2_000);
    let (_b, mut b, _) = store_at(2_500);
    let (_c, mut c, _) = store_at(10_000);
    let (_d, mut d, _) = store_at(10_000);
    a.append(saved("alpha", "from a")).unwrap();
    clock_a.set(3_000);
    a.append(enabled("alpha", false)).unwrap();
    b.append(saved("alpha", "from b")).unwrap();
    b.append(saved("beta", "only b")).unwrap();

    // `c` hears of the older events last, `d` the other way round.
    deliver(&a, &mut c);
    let late = deliver(&b, &mut c);
    deliver(&b, &mut d);
    let also_late = deliver(&a, &mut d);

    assert!(late.skills_changed);
    assert!(late.rebuilds >= 1);
    assert!(also_late.skills_changed);
    let expected = [
        entry("alpha", "from b", false),
        entry("beta", "only b", true),
    ];
    assert_eq!(skills(&c.reader().unwrap()), expected);
    assert_eq!(skills(&d.reader().unwrap()), expected);
}

#[test]
fn a_skill_event_reaches_the_account_but_belongs_to_no_task() {
    let (_a, mut a, _) = store_at(2_000);
    let (_b, mut b, _) = store_at(10_000);
    a.append(saved("alpha", "a")).unwrap();

    let ingested = deliver(&a, &mut b);

    assert!(ingested.skills_changed);
    assert!(!ingested.projects_changed);
    assert!(!ingested.automations_changed);
    assert_eq!(ingested.rebuilds, 0);
    assert_eq!(skills(&b.reader().unwrap()), [entry("alpha", "a", true)]);
}
