//! References to host models, and how they render over the wire.
//!
//! A package that points at any host model (a comment's author, a like's subject) stores the
//! model's morph name and key, never a type path. [`ModelRef`] is that pair, and its JSON is
//! `{"type": "post", "id": 1}`.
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

use std::sync::Arc;

use laravel::container::Registrar;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::async_trait;

/// A host model, by morph name and key. Serializes as `{"type": .., "id": ..}`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ModelRef<K = i64> {
    /// The model's morph name, such as `post` (`Model::META.morph`).
    #[serde(rename = "type")]
    pub kind: String,
    /// The model's key.
    pub id: K,
}

impl<K> ModelRef<K> {
    /// A reference from a morph name and a key.
    pub fn new(kind: impl Into<String>, id: K) -> Self {
        Self { kind: kind.into(), id }
    }
}

#[cfg(feature = "database")]
impl<K: Clone> ModelRef<K> {
    /// The reference to `model`: its morph name (`#[model(morph = "..")]`, or the snake-case
    /// struct name) and its key. Never a type path.
    pub fn of<M: laravel::model::Model<Key = K>>(model: &M) -> Self {
        Self {
            kind: M::META.morph.to_owned(),
            id: M::META.key.get(model).clone(),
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
