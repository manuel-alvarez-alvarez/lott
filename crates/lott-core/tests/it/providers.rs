//! The state rules of the `providers` capability: the sheet opens only for an
//! agent with the capability.

use lott_core::{Abilities, AgentEvent, Event, ModelCommand, State, action};

// Scenario: providers > Provider sheet without the capability > Agent without providers
#[test]
fn agent_without_providers() {
    let mut state = State::default();
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities: Abilities::default(),
        auth_methods: Vec::new(),
    }));
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state.take_commands();

    state.update(Event::Run(action::action("providers.view").unwrap()));

    assert_eq!(state.take_commands(), Vec::<ModelCommand>::new());
    assert!(state.provider_sheet().is_none());
    assert_eq!(
        state.footer_message(),
        Some("The agent cannot configure providers")
    );
}
