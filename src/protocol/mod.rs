pub mod anthropic;
pub mod chat;
pub mod responses;

use axum::http::StatusCode;
use serde_json::{Value, json};

#[derive(Debug)]
pub struct ValidationError {
    pub status: StatusCode,
    pub message: String,
    pub param: Option<&'static str>,
}

impl ValidationError {
    pub fn invalid(message: impl Into<String>, param: Option<&'static str>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
            param,
        }
    }

    pub fn response(&self) -> Value {
        json!({"error": {
            "message": self.message,
            "type": "invalid_request_error",
            "param": self.param,
            "code": "invalid_request_error"
        }})
    }
}

pub fn model_name(body: &Value) -> Result<&str, ValidationError> {
    body.get("model")
        .and_then(Value::as_str)
        .ok_or_else(|| ValidationError::invalid("model is required", Some("model")))
}

pub fn validate_model(body: &Value) -> Result<(), ValidationError> {
    model_name(body)?;
    Ok(())
}

pub fn set_model(body: &mut Value, model: &str) {
    if let Some(object) = body.as_object_mut() {
        object.insert("model".into(), Value::String(model.into()));
    }
}

/// Chat tool messages carry text only. When a tool result holds images, the
/// tool message keeps its text (or this note) and the images follow in the
/// next user message.
pub const TOOL_RESULT_IMAGE_NOTE: &str =
    "The image content of this tool result is attached in the next user message.";

/// Text part that introduces one tool result's images in that user message.
pub fn tool_result_image_label(tool_call_id: &Value) -> Value {
    let id = match tool_call_id {
        Value::String(id) => id.clone(),
        other => other.to_string(),
    };
    json!({"type":"text","text":format!("Images from tool result {id}:")})
}

/// Model-facing stand-in for a document or file the Chat route cannot carry.
/// It never repeats the document data.
pub fn unsupported_document_placeholder(kind: &str, name: Option<&str>) -> String {
    let name = name
        .map(|name| {
            name.chars()
                .filter(|c| !c.is_control() && *c != '"')
                .take(200)
                .collect::<String>()
        })
        .filter(|name| !name.trim().is_empty())
        .map(|name| format!(" \"{name}\""))
        .unwrap_or_default();
    format!(
        "[{kind}{name} omitted: this model route cannot accept PDF or file content, so it was \
         not delivered to the model. It must be provided as images or text instead.]"
    )
}

/// Text assembled from original text and placeholders. Adjacent original text
/// joins as before; a placeholder is set off by line breaks.
#[derive(Default)]
pub struct PlaceholderText {
    text: String,
    after_placeholder: bool,
}

impl PlaceholderText {
    pub fn push_text(&mut self, text: &str) {
        if self.after_placeholder && !text.is_empty() {
            self.text.push('\n');
            self.after_placeholder = false;
        }
        self.text.push_str(text);
    }

    pub fn push_placeholder(&mut self, placeholder: &str) {
        if !self.text.is_empty() {
            self.text.push('\n');
        }
        self.text.push_str(placeholder);
        self.after_placeholder = true;
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn into_string(self) -> String {
        self.text
    }
}
