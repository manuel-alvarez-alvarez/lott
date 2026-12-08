//! The identifiers and the content blocks of the model.

use std::sync::Arc;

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
    /// The ID of a session cursor, from the agent. It is valid only in its session.
    CursorId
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
        /// The bytes of the image: an attached image to send to the agent, or
        /// an image of the agent. Absent after `lott` dropped them, and for an
        /// image of a sent prompt in the timeline.
        data: Option<Arc<[u8]>>,
    },
    Audio {
        mime_type: String,
        /// The size of the data after the base64 decoding, in bytes.
        size: u64,
        /// The bytes of the audio. Absent after `lott` dropped them.
        data: Option<Arc<[u8]>>,
    },
    ResourceLink {
        name: String,
        title: Option<String>,
        description: Option<String>,
        uri: String,
        /// Size of the file in bytes. Absent for directories or when unknown.
        size: Option<u64>,
        /// MIME type when known. Absent for directories or unknown extensions.
        mime_type: Option<String>,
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

/// Drop raw image bytes and embedded file text before storing a sent prompt in
/// the timeline, so the user message keeps chips at their places without
/// retaining or displaying file contents or image data.
pub fn timeline_prompt_content(content: PromptContent) -> PromptContent {
    content
        .into_iter()
        .map(|block| match block {
            ContentBlock::Image {
                mime_type, size, ..
            } => ContentBlock::Image {
                mime_type,
                size,
                data: None,
            },
            ContentBlock::Resource {
                uri,
                mime_type,
                body,
            } if uri.starts_with("file://") => ContentBlock::Resource {
                uri,
                mime_type,
                body: match body {
                    ResourceBody::Text(_) => ResourceBody::Text(String::new()),
                    blob => blob,
                },
            },
            other => other,
        })
        .collect()
}
