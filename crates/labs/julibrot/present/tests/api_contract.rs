use std::sync::Arc;

use ember_julibrot_present::{
    FrameReceipt, FrameState, HotSlot, PresentConfig, PresentError, PresentEvent, PresentEvents,
    PresentFacts, PresentHot, PresentMain, PresentationLedgerEntry, Presenter, Warp, WarpPlan,
};
use ember_lab_heap::HeapPresentResources;

#[allow(clippy::type_complexity)]
type NewPresenter = fn(
    Arc<wgpu::Device>,
    Arc<wgpu::Queue>,
    HeapPresentResources,
    PresentConfig,
) -> Result<Presenter, PresentError>;
type RecordObservation = fn(&mut Presenter, u64, Option<u64>, Option<u64>, Option<u64>);

#[test]
fn app_facing_callable_surface_has_the_pinned_signatures() {
    let new: NewPresenter = Presenter::new;
    let set_main: fn(&mut Presenter, PresentMain) = Presenter::set_main;
    let write_hot: fn(&mut Presenter, HotSlot, PresentHot, bool) = Presenter::write_hot;
    let submit_scene: fn(&mut Presenter, HotSlot, f64) -> Result<u64, PresentError> =
        Presenter::submit_scene;
    let frame: for<'a> fn(
        &mut Presenter,
        FrameState<'a>,
        HotSlot,
    ) -> Result<FrameReceipt, PresentError> = Presenter::frame;
    let poll_fixed: fn(&mut Presenter, f64) -> PresentEvents = Presenter::poll_fixed;
    let facts: fn(&Presenter) -> PresentFacts = Presenter::facts;
    let record_presented_observation: RecordObservation = Presenter::record_presented_observation;
    let pending_draw: fn(&Presenter, u64) -> Option<&PresentationLedgerEntry> =
        Presenter::pending_draw;
    let discard_presentation: fn(&mut Presenter, u64) = Presenter::discard_presentation;
    let cancel_frame_readback: fn(&mut Presenter) = Presenter::cancel_frame_readback;
    let warp: fn(
        &ember_julibrot_present::SceneFrame,
        &ember_julibrot_present::Pose,
        &ember_julibrot_present::Pose,
    ) -> WarpPlan = Warp::reproject;
    std::hint::black_box(new);
    std::hint::black_box(set_main);
    std::hint::black_box(write_hot);
    std::hint::black_box(submit_scene);
    std::hint::black_box(frame);
    std::hint::black_box(poll_fixed);
    std::hint::black_box(facts);
    std::hint::black_box(record_presented_observation);
    std::hint::black_box(pending_draw);
    std::hint::black_box(discard_presentation);
    std::hint::black_box(cancel_frame_readback);
    std::hint::black_box(warp);
}

#[test]
fn pending_surface_contract_has_one_warp_completion_identity() {
    let measurement = ember_julibrot_present::SubmissionMeasurement {
        kind: ember_julibrot_present::SubmissionKind::Warp,
        id: 41,
        completion_sequence: 43,
        source_scene_id: Some(9),
        sample_class: ember_julibrot_present::SampleClass::Measured,
        precision_mode: "PictureFast",
        wall_ms: 2.5,
        fence_wait_ms: 1.5,
        polls: 3,
    };
    let event = PresentEvent::WarpCompleted { measurement };
    let PresentEvent::WarpCompleted { measurement } = event else {
        panic!("constructed event changed kind");
    };
    assert_eq!(measurement.id, 41);
    assert_eq!(measurement.completion_sequence, 43);
    assert_eq!(
        measurement.kind,
        ember_julibrot_present::SubmissionKind::Warp
    );
}
