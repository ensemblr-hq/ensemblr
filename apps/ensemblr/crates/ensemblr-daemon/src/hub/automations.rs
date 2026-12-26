//! What summaries subscribers hear of the Fleet's list and of automations
//! (ADR 0250, 0276). Each keeps only the newest of what a subscriber that is
//! behind hasn't heard.

use ensemblr_protocol::{AutomationHost, AutomationList, AutomationUpdate, Update};

use super::{Hub, Summaries};
use crate::outbox::Delivery;

impl Hub {
    /// Who runs automations may have changed: every summaries subscriber hears
    /// `host`, and one that is behind hears only the last.
    pub(crate) fn automation_host(&self, host: &AutomationHost) {
        self.change(|state| {
            for subscriber in &mut state.summaries {
                subscriber.host = Some(host.clone());
            }
        });
    }

    /// A Project's automations changed: every summaries subscriber hears the
    /// newest list of them, and a subscriber that is behind hears only the
    /// last one.
    pub(crate) fn automations_changed(&self, list: &AutomationList) {
        self.change(|state| {
            for subscriber in &mut state.summaries {
                subscriber.automations.insert(list.project, list.clone());
            }
        });
    }

    /// The Fleet's list changed, by a request or by gossip: every summaries
    /// subscriber hears of it and asks for the Fleet again.
    pub(crate) fn fleet_changed(&self) {
        self.change(|state| {
            for subscriber in &mut state.summaries {
                subscriber.fleet = true;
            }
        });
    }
}

/// Tells `subscriber` the Fleet's list changed, if it hasn't heard. Answers
/// whether to keep it.
pub(super) fn send_fleet(subscriber: &mut Summaries) -> bool {
    if !subscriber.fleet || !subscriber.dirty.is_empty() || subscriber.harnesses {
        return true;
    }
    match subscriber.subscriber.send(Update::FleetChanged) {
        Delivery::Sent => {
            subscriber.fleet = false;
            true
        }
        Delivery::Full => true,
        Delivery::Closed => false,
    }
}

/// Sends `subscriber` the automations of the Projects that changed since it
/// last heard, one update each. Answers whether to keep it.
pub(super) fn send_automations(subscriber: &mut Summaries) -> bool {
    if subscriber.automations.is_empty()
        || !subscriber.dirty.is_empty()
        || subscriber.harnesses
        || subscriber.fleet
    {
        return true;
    }
    while let Some((project, list)) = subscriber.automations.pop_first() {
        match subscriber
            .subscriber
            .send(Update::Automation(AutomationUpdate::Changed(list.clone())))
        {
            Delivery::Sent => {}
            Delivery::Full => {
                subscriber.automations.insert(project, list);
                return true;
            }
            Delivery::Closed => return false,
        }
    }
    true
}

/// Sends `subscriber` who runs automations, if that changed since it last
/// heard and everything before it went. Answers whether to keep it.
pub(super) fn send_host(subscriber: &mut Summaries) -> bool {
    if !subscriber.dirty.is_empty()
        || subscriber.harnesses
        || subscriber.fleet
        || !subscriber.automations.is_empty()
    {
        return true;
    }
    let Some(host) = subscriber.host.take() else {
        return true;
    };
    let update = Update::Automation(AutomationUpdate::Host(host.clone()));
    match subscriber.subscriber.send(update) {
        Delivery::Sent => true,
        Delivery::Full => {
            subscriber.host = Some(host);
            true
        }
        Delivery::Closed => false,
    }
}
