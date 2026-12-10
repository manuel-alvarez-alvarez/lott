//! The `providers` capability: the providers that `lott` sets from the
//! configuration file, and the sheet that lists and disables them.

use crate::agent::ProviderInfo;
use crate::catalog::SelectedAgent;
use crate::settings::Provider;
use crate::{Connection, ModelCommand, Overlay, State, commands, safe_text};

/// The reason that `providers.view` gives while the agent has no providers.
pub(crate) const CANNOT_CONFIGURE: &str = "The agent cannot configure providers";
/// The reason that `providers.disable` gives for a required provider.
pub(crate) const REQUIRED: &str = "A required provider cannot be disabled";

const NOT_CONNECTED: &str = "The agent is not connected";

/// What the sheet knows about the list of the agent.
#[derive(Debug, Default)]
enum Load {
    /// `providers/list` is pending.
    #[default]
    Loading,
    Ready(Vec<ProviderInfo>),
    /// The text of the error of `providers/list`.
    Failed(String),
}

/// The state of the provider sheet.
#[derive(Debug, Default)]
pub(crate) struct ProvidersState {
    load: Load,
    pub(crate) selected: usize,
}

/// A row of the provider sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProviderRow {
    /// A provider of the agent.
    Provider {
        id: String,
        /// The API type and the base URL in effect. `None`: disabled.
        current: Option<(String, String)>,
        required: bool,
    },
    /// A row with no effect: `Loading`, `No providers` or an error.
    Message(String),
}

/// The provider sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderSheetView {
    pub rows: Vec<ProviderRow>,
    pub selected: usize,
}

impl State {
    /// The providers of the configuration file for the selected agent.
    fn configured_providers(&self) -> Vec<(String, Provider)> {
        let name = match &self.selected_agent {
            Some(SelectedAgent::Named { name }) => name,
            Some(SelectedAgent::Registry { id }) => id,
            Some(SelectedAgent::Program { .. }) | None => return Vec::new(),
        };
        self.settings
            .agents
            .get(name)
            .map_or_else(Vec::new, |agent| {
                agent
                    .providers
                    .iter()
                    .map(|(id, provider)| (id.clone(), provider.clone()))
                    .collect()
            })
    }

    /// Send each provider of the file, when the agent has the capability.
    /// The handshake calls it before the first session setup request.
    pub(crate) fn set_configured_providers(&mut self) {
        if !self.abilities.providers {
            return;
        }
        for (id, provider) in self.configured_providers() {
            self.commands
                .push(ModelCommand::SetProvider { id, provider });
        }
    }

    /// Write a warning note in the visible session, or keep it for the first.
    pub(crate) fn provider_set_failed(&mut self, id: &str, text: &str) {
        let text = format!("Provider {id}: {text}");
        self.note_log_file_fault(text);
    }

    pub(crate) fn provider_list(&mut self, rows: Vec<ProviderInfo>) {
        self.providers.load = Load::Ready(rows);
    }

    pub(crate) fn provider_list_failed(&mut self, text: &str) {
        self.providers.load = Load::Failed(safe_text(text));
    }

    pub(crate) fn provider_disabled(&mut self) {
        self.commands.push(ModelCommand::ListProviders);
    }

    fn provider_rows(&self) -> Vec<ProviderRow> {
        match &self.providers.load {
            Load::Loading => vec![ProviderRow::Message("Loading".to_owned())],
            Load::Failed(text) => vec![ProviderRow::Message(text.clone())],
            Load::Ready(list) if list.is_empty() => {
                vec![ProviderRow::Message("No providers".to_owned())]
            }
            Load::Ready(list) => list
                .iter()
                .map(|info| ProviderRow::Provider {
                    id: safe_text(&info.id),
                    current: info
                        .current
                        .as_ref()
                        .map(|(api, url)| (safe_text(api), safe_text(url))),
                    required: info.required,
                })
                .collect(),
        }
    }

    /// The provider sheet, while its overlay is open.
    pub fn provider_sheet(&self) -> Option<ProviderSheetView> {
        (self.views.overlay() == Some(Overlay::Providers)).then(|| {
            let rows = self.provider_rows();
            let selected = self.providers.selected.min(rows.len().saturating_sub(1));
            ProviderSheetView { rows, selected }
        })
    }

    /// The provider under the selection of the sheet.
    fn selected_provider(&self) -> Option<&ProviderInfo> {
        match &self.providers.load {
            Load::Ready(list) => {
                list.get(self.providers.selected.min(list.len().saturating_sub(1)))
            }
            _ => None,
        }
    }

    /// The reason that `providers.view` or `providers.disable` is not available.
    pub(crate) fn providers_unavailable(&self, id: &str) -> Option<&'static str> {
        match id {
            "providers.view" if !self.abilities.providers => Some(CANNOT_CONFIGURE),
            "providers.view" if !matches!(self.connection, Connection::Connected { .. }) => {
                Some(NOT_CONNECTED)
            }
            "providers.disable" if self.selected_provider().is_some_and(|p| p.required) => {
                Some(REQUIRED)
            }
            _ => None,
        }
    }

    /// `providers.view`: open the sheet and ask the agent for its providers.
    pub(crate) fn open_providers(&mut self) {
        self.providers = ProvidersState::default();
        self.commands.push(ModelCommand::ListProviders);
        self.views.open_overlay(Overlay::Providers);
    }

    /// A key of the provider sheet.
    pub(crate) fn run_providers(&mut self, id: &str) {
        let last = self.provider_rows().len().saturating_sub(1);
        let selected = self.providers.selected.min(last);
        match id {
            "list.up" => self.providers.selected = selected.saturating_sub(1),
            "list.down" => self.providers.selected = (selected + 1).min(last),
            "list.page_up" => {
                self.providers.selected = selected.saturating_sub(commands::PAGE);
            }
            "list.page_down" => {
                self.providers.selected = (selected + commands::PAGE).min(last);
            }
            "list.first" => self.providers.selected = 0,
            "list.last" => self.providers.selected = last,
            "list.cancel" => {
                self.views.close_focus();
            }
            "providers.disable" => {
                if let Some(info) = self.selected_provider() {
                    let id = info.id.clone();
                    self.commands.push(ModelCommand::DisableProvider(id));
                }
            }
            // `list.accept` has no effect.
            _ => {}
        }
    }
}
