//! The start of a registry agent: the index request, the consent, the
//! install, and the text of the start view.

use std::time::{Duration, Instant};

use crate::agent::{AgentFailure, FailureKind};
use crate::catalog::{
    self, Approval, IndexLoad, InstallEvent, InstallRequest, RegistryAvailability, RegistryEntry,
    RegistryStatus, SelectedAgent,
};
use crate::shell::{Dialog, Overlay};
use crate::{Connection, Exit, State, safe_text};

/// The key guard of the consent dialog.
const KEY_GUARD: Duration = Duration::from_millis(400);

/// How the run began: with the agent picker or with a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Picker,
    Named,
}

#[derive(Debug)]
enum Phase {
    Consent {
        since: Instant,
    },
    /// The approval waits for the write of `consent.json`.
    Saving,
    Downloading {
        received: u64,
        total: Option<u64>,
    },
    Installing,
}

/// A start of a registry agent that has not ended.
#[derive(Debug)]
struct Active {
    entry: RegistryEntry,
    origin: Origin,
    phase: Phase,
}

/// The registry data and the start of a registry agent.
#[derive(Debug, Default)]
pub(crate) struct Flow {
    consents: Vec<Approval>,
    consents_dirty: bool,
    quarantine_available: bool,
    index_requested: bool,
    active: Option<Active>,
    install: Option<InstallRequest>,
    cancel: bool,
    /// The count of the installs that started. An event of an older install
    /// is of no use.
    run: u64,
    /// The approval could not be stored.
    consent_failure: bool,
    /// The first row of the consent dialog that shows.
    consent_scroll: usize,
    prune: Option<(String, String)>,
    /// The agent that the run started, for the prune after the handshake.
    started: Option<(String, String, bool)>,
    /// The name of a package agent that starts.
    package_start: Option<String>,
    /// The text of a named agent that could not install.
    install_failure: Option<(String, String)>,
}

impl State {
    /// Set the approvals of `consent.json`.
    pub fn load_consents(&mut self, approvals: Vec<Approval>) {
        self.registry_flow.consents = approvals;
    }

    /// Take the approvals to write, after a change.
    pub fn take_consents(&mut self) -> Option<Vec<Approval>> {
        std::mem::take(&mut self.registry_flow.consents_dirty)
            .then(|| self.registry_flow.consents.clone())
    }

    /// Ask for the index when the registry is on and the picker needs it.
    pub(crate) fn request_index(&mut self) {
        if self.settings.registry.enabled {
            self.registry_flow.index_requested = true;
            self.agent_picker.registry_status = RegistryStatus::Loading;
        }
    }

    /// Take the request of the registry index, with the settings to use.
    pub fn take_index_request(&mut self) -> Option<crate::settings::Registry> {
        std::mem::take(&mut self.registry_flow.index_requested)
            .then(|| self.settings.registry.clone())
    }

    pub(crate) fn index_loaded(&mut self, load: IndexLoad) {
        self.registry_flow.quarantine_available = load.quarantine_available;
        self.agent_picker.registry_status = load.status;
        self.set_registry_entries(load.entries);
    }

    /// The registry entry with `id`, from the last index.
    pub fn registry_entry(&self, id: &str) -> Option<&RegistryEntry> {
        self.agent_picker
            .registry_entries
            .iter()
            .find(|e| e.id == id)
    }

    /// Start the registry entry that the user named on the command line.
    /// The entry must exist and must not be quarantined.
    pub fn start_named_registry_agent(&mut self, id: &str, now: Instant) {
        let Some(entry) = self.registry_entry(id).cloned() else {
            return;
        };
        self.now = Some(now);
        self.selected_agent = Some(SelectedAgent::Registry {
            id: entry.id.clone(),
        });
        self.agent_started = true;
        self.picker_active = false;
        self.connection = Connection::Unselected;
        if let RegistryAvailability::Unavailable(reasons) = &entry.availability {
            self.connection = Connection::Failed(AgentFailure {
                kind: FailureKind::NotAvailable {
                    reasons: reasons.clone(),
                },
                error_output: Vec::new(),
            });
            return;
        }
        self.begin_consent(entry, Origin::Named, now);
    }

    pub(crate) fn begin_consent(&mut self, entry: RegistryEntry, origin: Origin, now: Instant) {
        let Some(plan) = &entry.plan else {
            return;
        };
        let approved = self
            .registry_flow
            .consents
            .iter()
            .any(|a| a.id == entry.id && a.version == entry.version && a.kind == plan.kind);
        self.registry_flow.consent_scroll = 0;
        self.views.close_overlay();
        self.picker_active = false;
        self.selected_agent = Some(SelectedAgent::Registry {
            id: entry.id.clone(),
        });
        self.registry_flow.active = Some(Active {
            entry,
            origin,
            phase: Phase::Consent { since: now },
        });
        if approved {
            self.proceed();
        } else {
            self.views.open_dialog(Dialog::Consent);
        }
    }

    /// The lines of the consent dialog, while it shows.
    pub fn consent_lines(&self) -> Option<Vec<String>> {
        let active = self.registry_flow.active.as_ref()?;
        matches!(active.phase, Phase::Consent { .. }).then_some(())?;
        catalog::consent_lines(&active.entry, self.registry_flow.quarantine_available)
    }

    pub(crate) fn consent_yes(&mut self, now: Instant) {
        let Some(Active {
            phase: Phase::Consent { since },
            entry,
            ..
        }) = &self.registry_flow.active
        else {
            return;
        };
        // A key that the user typed for the composer must not approve.
        if now < *since + KEY_GUARD {
            return;
        }
        let Some(plan) = &entry.plan else {
            return;
        };
        let approval = Approval {
            id: entry.id.clone(),
            version: entry.version.clone(),
            kind: plan.kind,
        };
        if !self.registry_flow.consents.contains(&approval) {
            self.registry_flow.consents.push(approval);
        }
        // The agent starts only after the approval is stored.
        self.registry_flow.consents_dirty = true;
        self.registry_flow.consent_failure = false;
        if let Some(active) = &mut self.registry_flow.active {
            active.phase = Phase::Saving;
        }
        self.views.close_focus();
    }

    /// The host wrote `consent.json`, or could not.
    pub fn consent_saved(&mut self, stored: bool) {
        let Some(active) = &self.registry_flow.active else {
            return;
        };
        if !matches!(active.phase, Phase::Saving) {
            return;
        }
        if stored {
            self.proceed();
            return;
        }
        // No approval, no start.
        if let Some(plan) = &active.entry.plan {
            let (id, version, kind) = (&active.entry.id, &active.entry.version, plan.kind);
            self.registry_flow
                .consents
                .retain(|a| !(a.id == *id && a.version == *version && a.kind == kind));
        }
        let origin = active.origin;
        match origin {
            Origin::Picker => {
                self.go_back();
                self.set_footer_message("Could not store the approval");
            }
            Origin::Named => {
                self.registry_flow.consent_failure = true;
                self.registry_flow.active = None;
            }
        }
    }

    pub(crate) fn consent_no(&mut self) {
        self.views.close_focus();
        self.go_back();
    }

    /// After the approval: install, or start.
    fn proceed(&mut self) {
        let Some(active) = &mut self.registry_flow.active else {
            return;
        };
        let Some(plan) = active.entry.plan.clone() else {
            return;
        };
        let entry = &active.entry;
        let installed = matches!(
            &entry.availability,
            RegistryAvailability::Binary { installed_version: Some(v) } if *v == entry.version
        );
        if let (Some(install), false) = (&plan.install, installed) {
            self.registry_flow.install = Some(install.clone());
            self.registry_flow.run += 1;
            active.phase = Phase::Downloading {
                received: 0,
                total: None,
            };
            self.connection = Connection::Unselected;
            return;
        }
        let is_binary = plan.install.is_some();
        let protocol = self.settings.agent_protocol(&entry.id);
        self.registry_flow.started = Some((entry.id.clone(), entry.version.clone(), is_binary));
        self.registry_flow.package_start = (!is_binary).then(|| safe_text(&entry.name));
        self.registry_flow.active = None;
        self.agent_started = true;
        self.connection = Connection::Connecting;
        let mut command = plan.command;
        command.protocol = protocol;
        self.pending_start = Some(command);
    }

    fn go_back(&mut self) {
        let origin = self.registry_flow.active.take().map(|a| a.origin);
        self.registry_flow.install = None;
        match origin {
            Some(Origin::Picker) => {
                self.selected_agent = None;
                self.picker_active = true;
                self.connection = Connection::Unselected;
                self.views.open_overlay(Overlay::AgentPicker);
            }
            _ => self.end(Exit::Quit),
        }
    }

    pub(crate) fn install_running(&self) -> bool {
        self.registry_flow
            .active
            .as_ref()
            .is_some_and(|a| matches!(a.phase, Phase::Downloading { .. } | Phase::Installing))
    }

    /// `Esc` during the download: stop it and go back.
    pub(crate) fn cancel_install(&mut self) {
        self.registry_flow.cancel = true;
        self.registry_flow.install = None;
        self.go_back();
    }

    /// Take the install to start, with its run number. The events of the
    /// install carry the number.
    pub fn take_install_request(&mut self) -> Option<(u64, InstallRequest)> {
        let run = self.registry_flow.run;
        self.registry_flow
            .install
            .take()
            .map(|request| (run, request))
    }

    /// Whether the user cancelled the running install.
    pub fn take_install_cancel(&mut self) -> bool {
        std::mem::take(&mut self.registry_flow.cancel)
    }

    pub(crate) fn install_event(&mut self, run: u64, event: InstallEvent, now: Instant) {
        if run != self.registry_flow.run {
            return;
        }
        let Some(active) = &mut self.registry_flow.active else {
            return;
        };
        if matches!(active.phase, Phase::Consent { .. } | Phase::Saving) {
            return;
        }
        match event {
            InstallEvent::Downloading { received, total } => {
                active.phase = Phase::Downloading { received, total };
            }
            InstallEvent::Installing => active.phase = Phase::Installing,
            InstallEvent::Done => {
                // The program exists now. Start it.
                let entry = &mut active.entry;
                entry.availability = RegistryAvailability::Binary {
                    installed_version: Some(entry.version.clone()),
                };
                self.proceed();
            }
            InstallEvent::Failed { cause } => {
                let name = safe_text(&active.entry.name);
                let cause = safe_text(&cause);
                let origin = active.origin;
                self.registry_flow.active = None;
                match origin {
                    Origin::Picker => {
                        self.selected_agent = None;
                        self.picker_active = true;
                        self.connection = Connection::Unselected;
                        self.views.open_overlay(Overlay::AgentPicker);
                        self.now = Some(now);
                        self.set_footer_message(format!("Could not install {name}: {cause}"));
                    }
                    Origin::Named => {
                        self.registry_flow.install_failure = Some((name, cause));
                    }
                }
            }
            InstallEvent::Cancelled => {}
        }
    }

    /// After the handshake of a binary registry agent, remove each other
    /// version of it.
    pub(crate) fn registry_connected(&mut self) {
        if let Some((id, version, true)) = self.registry_flow.started.take() {
            self.registry_flow.prune = Some((id, version));
        }
    }

    /// Take the agent whose other versions the host removes.
    pub fn take_prune(&mut self) -> Option<(String, String)> {
        self.registry_flow.prune.take()
    }

    /// The lines of the start view about the download, the install and the
    /// start of a registry agent.
    pub fn registry_start_lines(&self) -> Vec<String> {
        if let Some((name, cause)) = &self.registry_flow.install_failure {
            return vec![format!("Could not install {name}"), cause.clone()];
        }
        if self.registry_flow.consent_failure {
            return vec!["Could not store the approval".to_owned()];
        }
        let Some(active) = &self.registry_flow.active else {
            return Vec::new();
        };
        let name = safe_text(&active.entry.name);
        let version = safe_text(&active.entry.version);
        match &active.phase {
            Phase::Consent { .. } | Phase::Saving => Vec::new(),
            Phase::Downloading { received, total } => {
                let mut size = catalog::mebibytes(*received);
                if let Some(total) = total {
                    size.push_str(" of ");
                    size.push_str(&catalog::mebibytes(*total));
                }
                vec![format!("Downloading {name} {version}"), size]
            }
            Phase::Installing => vec![format!("Installing {name} {version}")],
        }
    }

    /// The text of the start view of a package agent before the handshake.
    pub fn package_start_text(&self) -> Option<String> {
        self.registry_flow
            .package_start
            .as_ref()
            .filter(|_| matches!(self.connection, Connection::Connecting))
            .map(|name| format!("Starting {name} (first run downloads the package)"))
    }
}

impl State {
    /// The first row of the consent dialog that shows. A dialog that is
    /// taller than the screen scrolls, so that the user can read each line.
    pub fn consent_scroll(&self) -> usize {
        self.registry_flow.consent_scroll
    }

    /// Scroll the consent dialog by `delta` rows, within its content.
    pub(crate) fn scroll_consent(&mut self, delta: isize) {
        let Some(lines) = self.consent_lines() else {
            return;
        };
        let width = usize::from(self.screen.columns).saturating_sub(2);
        let rows: usize = lines
            .iter()
            .map(|line| catalog::wrapped_rows(line, width))
            .sum::<usize>()
            + 1;
        // The dialog has the rows of the screen, less the footer, the top row
        // and the two borders.
        let visible = usize::from(self.screen.rows).saturating_sub(4);
        let max = rows.saturating_sub(visible);
        let scroll = self.registry_flow.consent_scroll;
        self.registry_flow.consent_scroll = if delta < 0 {
            scroll.saturating_sub(delta.unsigned_abs())
        } else {
            (scroll + delta.unsigned_abs()).min(max)
        };
    }
}
