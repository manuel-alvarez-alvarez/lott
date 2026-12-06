//! The identifiers and the content blocks of the model.

macro_rules! id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(pub String);

        impl From<&str> for $name {
            fn from(id: &str) -> Self {
                $name(id.to_owned())
            }
        }

        impl From<String> for $name {
            fn from(id: String) -> Self {
                $name(id)
            }
        }
    };
}

id!(
    /// The ID of a session, from the agent.
    SessionId
);
id!(
    /// The ID of a message, from the agent. It is valid only in its session.
    MessageId
);
id!(
    /// The ID of a tool call, from the agent. It is valid only in its session.
    ToolCallId
);
id!(
    /// The ID of a display terminal, from the agent.
    TerminalId
);
id!(
    /// The ID of a plan, from the agent.
    PlanId
);
id!(
    /// The ID of a compaction, from the agent.
    CompactionId
);
id!(
    /// The ID of a request of the agent that waits for the user.
    RequestId
);

/// The ID that `lott` gives to a prompt that it sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PromptId(pub u64);

/// One block of content: of a message, a prompt, a tool call or a summary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContentBlock {
    Text(String),
    Image {
        mime_type: String,
        /// The size of the data after the base64 decoding, in bytes.
        size: u64,
    },
    Audio {
        mime_type: String,
        /// The size of the data after the base64 decoding, in bytes.
        size: u64,
    },
    ResourceLink {
        name: String,
        uri: String,
    },
    Resource {
        uri: String,
        mime_type: Option<String>,
        body: ResourceBody,
    },
    /// A block of a type that `lott` does not know. It keeps the type name.
    Unsupported {
        type_name: String,
    },
}

/// The content of an embedded resource.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResourceBody {
    Text(String),
    Blob {
        /// The size of the data after the base64 decoding, in bytes.
        size: u64,
    },
}

/// The content blocks of one prompt.
pub type PromptContent = Vec<ContentBlock>;
