//! es-client: End Ship の処理の中身（開通、同期、Prism の取得と起動）。

mod client;
pub mod db;
pub mod diff;
pub mod error;
pub mod gateway;
pub mod host;
pub mod launch;
pub mod mods;
pub mod paths;
pub mod prism;
pub mod secrets;
pub mod state;
pub mod sync;
pub mod usermods;
pub mod version;

pub use client::{AddResult, Client, ProfileUpdate, UpdateResult};
pub use error::Error;
pub use usermods::{UserMod, UserModState};
