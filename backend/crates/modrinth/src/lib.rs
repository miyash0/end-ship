//! es-modrinth: `ModSource` の Modrinth 実装。feature `fake` でテスト用の偽サーバを提供する。

mod client;
mod wire;
#[cfg(feature = "fake")]
pub mod fake;

pub use client::*;
#[cfg(feature = "fake")]
pub use fake::{FakeHandle, FakeModrinth};
