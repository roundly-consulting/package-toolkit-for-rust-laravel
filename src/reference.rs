//! References to host models, and how they render over the wire.
//!
//! A package that points at any host model (a comment's author, a like's subject) stores the
//! model's morph name and key, never a type path. [`ModelRef`] is that pair, and its JSON is
//! `{"type": "post", "id": 1}`. The key is a [`RefKey`]: an integer, or a string for UUID, ULID
//! and other text keys (`{"type": "team", "id": "0190…"}`).
//!
//! Responses render references through the [`RenderReference`] contract. The default,
//! [`DefaultReference`], gives `{"id": .., "type": ..}`. An application that wants more (a name,
//! an avatar) swaps in its own renderer after the providers have run:
//!
//! ```ignore
//! use std::sync::Arc;
//! use package_toolkit_for_rust_laravel::reference::RenderReference;
//!
//! Application::configure().with_services(|app| {
//!     app.instance_as(Arc::new(UserCards) as Arc<dyn RenderReference>);
//! });
//! ```
//!
//! The renderer gets every reference of a response at once, with the role they play (such as
//! `comments.author`), so it can load what it needs with one query per type.

use std::fmt;
use std::sync::Arc;

use laravel::container::Registrar;
use laravel::str::{Ulid, Uuid};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::async_trait;

/// A host model's key: an integer, or a string (a UUID, a ULID, a slug).
///
/// Serializes as the bare value, so `{"id": 7}` and `{"id": "0190…"}` stay the same JSON the
/// PHP twin sends. Build one with `From`/`Into` from any integer up to `u32`/`i64`, a `String`,
/// a `&str`, a [`Uuid`] or a [`Ulid`] (written in their usual text form).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RefKey {
    /// An integer key, such as an auto-incrementing `id`.
    Int(i64),
    /// A string key: a UUID, a ULID or any other text key.
    String(String),
}

impl fmt::Display for RefKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Int(id) => write!(formatter, "{id}"),
            Self::String(id) => formatter.write_str(id),
        }
    }
}

macro_rules! int_keys {
    ($($int:ty),*) => {$(
        impl From<$int> for RefKey {
            fn from(id: $int) -> Self {
                Self::Int(i64::from(id))
            }
        }
    )*};
}

int_keys!(i8, i16, i32, i64, u8, u16, u32);

impl From<String> for RefKey {
    fn from(id: String) -> Self {
        Self::String(id)
    }
}

impl From<&str> for RefKey {
    fn from(id: &str) -> Self {
        Self::String(id.to_owned())
    }
}

impl From<Uuid> for RefKey {
    fn from(id: Uuid) -> Self {
        Self::String(id.to_string())
    }
}

impl From<Ulid> for RefKey {
    fn from(id: Ulid) -> Self {
        Self::String(id.to_string())
    }
}

/// A host model, by morph name and key. Serializes as `{"type": .., "id": ..}`, with the key as
/// a bare number or string.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ModelRef {
    /// The model's morph name, such as `post` (`Model::META.morph`).
    #[serde(rename = "type")]
    pub kind: String,
    /// The model's key.
    pub id: RefKey,
}

impl ModelRef {
    /// A reference from a morph name and a key (`7`, `"acme"`, a `Uuid`, …).
    pub fn new(kind: impl Into<String>, id: impl Into<RefKey>) -> Self {
        Self {
            kind: kind.into(),
            id: id.into(),
        }
    }

    /// The reference to `model`: its morph name (`#[model(morph = "..")]`, or the snake-case
    /// struct name) and its key. Never a type path.
    ///
    /// Works for every model whose key converts into a [`RefKey`]: the integer types up to
    /// `i64`/`u32`, `String`, `Uuid` and `Ulid`.
    #[cfg(feature = "database")]
    pub fn of<M>(model: &M) -> Self
    where
        M: laravel::model::Model,
        M::Key: Into<RefKey>,
    {
        Self {
            kind: M::META.morph.to_owned(),
            id: M::META.key.get(model).clone().into(),
        }
    }
}

/// Renders host-model references in responses.
#[async_trait]
pub trait RenderReference: Send + Sync {
    /// Renders `references`, which play `role` (such as `comments.author`), in the same order.
    async fn render(&self, role: &str, references: &[ModelRef]) -> laravel::Result<Vec<Value>>;
}

/// The default renderer: `{"id": .., "type": ..}`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultReference;

#[async_trait]
impl RenderReference for DefaultReference {
    async fn render(&self, _role: &str, references: &[ModelRef]) -> laravel::Result<Vec<Value>> {
        Ok(references
            .iter()
            .map(|reference| json!({ "id": reference.id, "type": reference.kind }))
            .collect())
    }
}

/// Registers [`DefaultReference`] as the renderer. Call it from your provider's `register`;
/// the application's own renderer, registered in `with_services`, replaces it.
pub fn register_default(app: &mut Registrar) {
    app.instance_as(Arc::new(DefaultReference) as Arc<dyn RenderReference>);
}

/// Renders `references` with the application's renderer, or the default one when none is
/// registered.
pub async fn render(role: &str, references: &[ModelRef]) -> laravel::Result<Vec<Value>> {
    match laravel::resolve::<dyn RenderReference>().await {
        Ok(renderer) => renderer.render(role, references).await,
        Err(_) => DefaultReference.render(role, references).await,
    }
}

/// Renders one reference.
pub async fn render_one(role: &str, reference: &ModelRef) -> laravel::Result<Value> {
    let mut rendered = render(role, std::slice::from_ref(reference)).await?;
    Ok(rendered.pop().unwrap_or(Value::Null))
}
