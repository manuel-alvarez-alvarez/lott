//! The questions of the agent in the screen reader mode: a form asks one
//! field at a time, and a URL question asks for the browser step.
//!
//! The answers go through the same checks and the same answer as the form
//! of the full screen UI.

use std::time::Instant;

use crate::State;
use crate::agent::QuestionAnswer;
use crate::model::RequestId;
use crate::model::{FieldKind, FormValue, QuestionMode};
use crate::reader::plain_blocks;

use super::QuestionState;
use super::checks::{self, FieldState};

/// The text of an empty answer to a required field with no default.
pub const REQUIRED: &str = "This field is required.";

/// The field of a form that the mode asks, or the step of a URL question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormPrompt {
    pub id: RequestId,
    /// The place of the field in the form.
    pub field: usize,
    /// The count of the answers that the field refused. A new count asks the
    /// field again.
    pub asks: u64,
    /// The message of the question and the title and the description of
    /// the form. The mode prints them before the first field.
    pub heading: Vec<String>,
    /// The label of the field.
    pub label: String,
    pub description: Vec<String>,
    pub required: bool,
    /// The default value of the field, as text.
    pub default: Option<String>,
    /// The choices of the field, with numbers from 1.
    pub choices: Vec<String>,
    /// The field takes more than one choice.
    pub multi: bool,
}

/// The text of a choice: its title, or its value.
fn choice_text(choice: &crate::model::Choice) -> String {
    crate::safe_text(choice.title.as_deref().unwrap_or(&choice.value))
}

impl State {
    /// The field that the form of the shown question asks now.
    pub fn reader_form(&self) -> Option<FormPrompt> {
        if !self.screen_reader() || !self.question_focused() {
            return None;
        }
        let (_, id, question) = self.shown_question()?;
        let ascii = self.settings.ui.ascii;
        let plain = |text: &str| -> Vec<String> {
            plain_blocks(text, ascii)
                .into_iter()
                .flat_map(|block| block.lines)
                .collect()
        };
        let mut heading = plain(&question.message);
        match &question.mode {
            QuestionMode::Url { url, .. } => {
                heading.push(crate::safe_text(url));
                Some(FormPrompt {
                    id,
                    field: 0,
                    asks: self.reader_asks,
                    heading,
                    label: "Open the URL in your browser. Then answer 1. /decline declines."
                        .to_owned(),
                    description: Vec::new(),
                    required: false,
                    default: None,
                    choices: vec!["The browser step is done".to_owned()],
                    multi: false,
                })
            }
            QuestionMode::Form(schema) => {
                let Some(QuestionState::Form(form)) = self.questions.get(&id) else {
                    return None;
                };
                let field = schema.fields.get(form.focus)?;
                heading.extend(schema.title.iter().map(|t| crate::safe_text(t)));
                if let Some(description) = &schema.description {
                    heading.extend(plain(description));
                }
                let choices: Vec<String> = checks::entries(field)
                    .unwrap_or_default()
                    .iter()
                    .map(choice_text)
                    .collect();
                let default = field.default.as_ref().map(|value| match value {
                    FormValue::Text(text) => checks::entries(field)
                        .and_then(|entries| {
                            entries.iter().find(|e| e.value == *text).map(choice_text)
                        })
                        .unwrap_or_else(|| crate::safe_text(text)),
                    FormValue::Number(number) => number.to_string(),
                    FormValue::Boolean(true) => "Yes".to_owned(),
                    FormValue::Boolean(false) => "No".to_owned(),
                    FormValue::List(values) => crate::safe_text(&values.join(", ")),
                });
                Some(FormPrompt {
                    id,
                    field: form.focus,
                    asks: self.reader_asks,
                    heading,
                    label: crate::safe_text(field.title.as_deref().unwrap_or(&field.name)),
                    description: field.description.as_deref().map(plain).unwrap_or_default(),
                    required: field.required,
                    default,
                    choices,
                    multi: matches!(field.kind, FieldKind::MultiChoice { .. }),
                })
            }
        }
    }

    /// End the shown question with `answer`. Return `false` when no
    /// question shows.
    pub(crate) fn reader_end_question(&mut self, answer: QuestionAnswer) -> bool {
        let Some((session, id, _)) = self.shown_question() else {
            return false;
        };
        let Some((_, request)) = self.request_of(&id) else {
            return false;
        };
        self.answer_question(session, &request, answer);
        true
    }

    /// The answer of the input line to the field that the form asks.
    pub(crate) fn reader_form_answer(&mut self, text: &str, now: Instant) {
        let trimmed = text.trim();
        if self.reader_menu_slash(trimmed, now) {
            return;
        }
        self.composer_mut().clear();
        let Some((_, id, question)) = self.shown_question() else {
            return;
        };
        let schema = match &question.mode {
            QuestionMode::Url { .. } => {
                if trimmed == "1" {
                    self.reader_end_question(QuestionAnswer::AcceptUrl);
                } else {
                    self.reader_refuse("Enter a number from 1 to 1.".to_owned());
                }
                return;
            }
            QuestionMode::Form(schema) => schema,
        };
        let Some(QuestionState::Form(mut form)) = self.questions.get(&id).cloned() else {
            return;
        };
        let Some(field) = schema.fields.get(form.focus) else {
            return;
        };
        match &mut form.fields[form.focus] {
            FieldState::Choice {
                selected, multi, ..
            } if !trimmed.is_empty() => {
                let count = selected.len();
                let numbers: Option<Vec<usize>> = trimmed
                    .split_whitespace()
                    .map(|word| {
                        word.parse::<usize>()
                            .ok()
                            .filter(|n| (1..=count).contains(n))
                    })
                    .collect();
                let Some(numbers) = numbers.filter(|n| *multi || n.len() == 1) else {
                    self.reader_refuse(format!("Enter a number from 1 to {count}."));
                    return;
                };
                selected.iter_mut().for_each(|s| *s = false);
                for number in numbers {
                    selected[number - 1] = true;
                }
            }
            FieldState::Text { text, caret } if !trimmed.is_empty() => {
                *text = trimmed.to_owned();
                *caret = text.chars().count();
            }
            // An empty answer keeps the default.
            _ => {}
        }
        if let Some(fault) = checks::fault(field, &form.fields[form.focus], true) {
            let cause = if fault == "Required" {
                REQUIRED.to_owned()
            } else {
                format!("{fault}.")
            };
            self.reader_refuse(cause);
            return;
        }
        form.focus += 1;
        if form.focus == schema.fields.len() {
            self.submit_form(&mut form, schema, &id);
        }
        // A form that has its answer has no state any more.
        if self.request_of(&id).is_some() {
            self.questions.insert(id, QuestionState::Form(form));
        }
    }

    /// Tell the cause of a refused answer, and ask the field again.
    fn reader_refuse(&mut self, cause: String) {
        self.reader_asks += 1;
        self.say(cause);
    }
}
