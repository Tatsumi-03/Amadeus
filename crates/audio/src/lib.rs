//! Amadeus's sound engine. One thread owns the decoder and the output; the app sends it commands.

mod engine;
mod ffi;
mod render;

pub use engine::{Engine, Event, Status};
pub use ffi::{Decoder, fingerprint};
pub use render::{Renderer, Source};
