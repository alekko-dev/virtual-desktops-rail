//! Platform-independent layout memory and action ordering. No shell or window calls.
pub mod admission;
mod display_recovery;
pub mod layout;
pub mod model;
pub mod operation;
pub mod saved;

pub use admission::{MinimizeObservation, MinimizeRejection};
pub use layout::{Desktop, Display, Identity, Layout, Snapshot, Window};
pub use model::{CaptureRequest, Click, ExternalRestore, Model, Runtime};
pub use operation::{
    Acceptance, Action, Effect, OperationState, Outcome, Pending, Request, Settled,
};
pub use saved::{LightSwitchTarget, Record, Saved};
