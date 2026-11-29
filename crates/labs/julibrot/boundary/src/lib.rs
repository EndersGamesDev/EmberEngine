//! Shared Julibrot wire data for the browser application and declaration generator.

pub mod facts;
pub mod saved;
pub mod timing;

pub use facts::{
    FrameCaptureWire, LevelTimingRecordWire, PageFactsWire, PageSavedViewWire,
    PresentationLedgerEntryWire, WorkerPageFactsWire,
};
pub use saved::{SavedCentre, SavedCoordinate, SavedView};
pub use timing::TimingLevel;

#[cfg(not(target_arch = "wasm32"))]
pub use facts::boundary_descriptions;
