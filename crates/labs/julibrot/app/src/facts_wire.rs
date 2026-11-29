//! Application parity tests for the shared Julibrot wire descriptions.

pub use ember_julibrot_boundary::facts::{
    FrameCaptureWire, LevelTimingRecordWire, PageFactsWire, PageSavedViewWire,
    PresentationLedgerEntryWire, WorkerPageFactsWire,
};

#[cfg(not(target_arch = "wasm32"))]
pub use ember_julibrot_boundary::facts::boundary_descriptions;

#[cfg(test)]
use crate::timing::TimingLevel;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_saved_view_description_round_trips_the_real_serializer() {
        let preset = crate::preset_row(0).expect("the first Julibrot preset exists");
        let row =
            crate::saved::saved_view_from_preset(preset).expect("the preset forms a saved view");
        let actual: serde_json::Value = serde_json::from_str(
            &crate::saved::saved_view_to_page_json(&row)
                .expect("the real page serializer accepts the row"),
        )
        .expect("real page JSON parses");
        let described: PageSavedViewWire = serde_json::from_value(actual.clone())
            .expect("the strict owned description accepts every real page field");
        assert_eq!(
            serde_json::to_value(described).expect("the description serializes"),
            actual,
        );
    }

    #[test]
    fn level_timing_description_round_trips_custom_null_fields() {
        let actual = crate::LevelTimingRecord {
            edit: 7,
            level: TimingLevel::Final,
            dispatch_us: Some(13),
            scene_us: Some(17),
            warp_us: Some(19),
            scene_callback_observation_us: Some(23),
            warp_callback_observation_us: Some(29),
            worker_reference_us: Some(31),
            worker_generation_us: Some(37),
            credit_wait_us: Some(41),
            request_transfer_us: Some(43),
            worker_round_trip_callback_observation_us: Some(47),
            acceptance_us: Some(53),
            reference_upload_us: Some(59),
            discarded: false,
        };
        let real = serde_json::to_value(actual).expect("the real timing record serializes");
        let described: LevelTimingRecordWire = serde_json::from_value(real.clone())
            .expect("the strict timing description accepts every real field");
        assert_eq!(
            serde_json::to_value(described).expect("the description serializes"),
            real,
        );
    }
}
