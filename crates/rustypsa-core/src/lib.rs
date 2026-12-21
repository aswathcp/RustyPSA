pub mod library;
pub mod model;
pub mod presets;

pub use library::*;
pub use model::*;
pub use presets::*;

pub const APP_NAME: &str = "RustyPSA";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
