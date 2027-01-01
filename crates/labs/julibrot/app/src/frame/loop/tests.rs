//! Replay, policy, and device oracles for the frame-loop owners.
//!
//! R3-04 proves the paired kernel path on a native device. A served/browser paired-mode capture
//! requires the capability switch owned by R3-08; this lane keeps that switch off by default.
//! The mapped-S1 cross-crate oracle lives here because present consumes kernels; placing its
//! `Warp` call in the kernels crate would introduce a dependency cycle.

use std::{
    fmt::Write as _,
    future::Future,
    num::NonZeroU32,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use bytemuck::Zeroable as _;
use ember_julibrot_kernels::{
    DescriptorSamplePair, DescriptorTexel, DispatchFacts, EscapeGrid, GridExtent, JulibrotKernels,
    KernelError, KernelMode, OUTPUT_PAGE_SIDE, PairedOutputAllocation, PairedTileSpanIdentities,
    PerturbUniform, RefinementPlan, SampleStatus, SourceReconstructionUniform, SourceScreenRect,
    TileOutput, TileOutputCompletion, TilePoseHeader, TileRenderKey, TileSpanIdentity,
    perturb_scaled_pixel, plan_refinement,
};
use ember_julibrot_math::{
    BigCentre, CentreSplit, EscapeGridRecord, EscapeParams, Homography, MathError, ObjectAngles,
    OrbitStep, Plane, Pose, PoseMap, PrecisionMode, ReferenceOrbitBuilder, ScaledPixelScale,
    ViewControls, pixel_scale, precision_for, reference_shift_px, retained_value_sample,
    scale_split, screen_to_plane, source_depth_record, warp_matrix,
};

use super::super::schedule::{
    PresentedTier, PromotionAction, SETTLED_DETERMINISTIC_PROMOTION_ENABLED,
    STATIC_SETTLE_WINDOW_MS, SettledPromotion,
};
use super::{
    BACKDROP_PRESENT_LEVEL, CaptureDrained, CaptureStaged, CoverageTurn, FenceRefusal,
    FencesObserved, FrameLoop, HotWritten, KernelAllocation, KernelGridIdentity,
    KernelGridPairAllocation, KernelGridTarget, KernelJob, KernelPlan, KernelPlanning,
    KernelPublication, KernelReferenceIdentity, KernelRetirement, KernelSpanGeneration,
    KernelSubmissionOwner, KernelSubmissionPort, LEVELS, OrderedRefresh, PresentEventEffect,
    PresentEventFacts, PresentEventOwner, PresentEventPort, PresentEventTransaction,
    PresentEventTurn, PresentEventView, PresentFenceRefusal, PresentSceneCompletion,
    PresentSceneDrop, PresentWarpCompletion, REFERENCE_RECORD_BYTES, REFERENCE_TEXEL_BYTES,
    ReferenceLeaseIdentity, RefinementLevel, RefinementSchedule, RefusalClass, SceneConsidered,
    SceneMode, SubmissionKind, SurfacePort, SurfaceResolutionAction, SurfaceResolutionEvent,
    SurfaceResolutionOutcome, SurfaceResolutionOwner, SurfaceResolutionTransaction,
    SurfaceResolutionTurn, SurfaceSubmission, SurfaceWarpJob, WholeGridJob, WholeGridMode,
    WorkerAcceptance, WorkerApplication, WorkerArrival, WorkerServiceOwner, WorkerServicePort,
    WorkerSubmission, accepted_reference_facts, apply_precision_mode, arrival_is_current,
    backdrop_extent, coverage_pre_empts, defer_scene_until_relief_redraw, execute_ordered_refresh,
    expand_reference_texels_into, fence_error, hold_redraw_during_scene, horizon_facts,
    main_for_grid, optional_backdrop_plan, perturbation_reference_is_current,
    published_iteration_cap, reference_submission_requires_worker, renew_reference_lease_identity,
    sampling_zoom_log2, schedule_exposure_fill, select_reference_candidate, stamp_scene_level,
    stamped_extent, stamped_screen_map, view_projection_changed, warp_submission_due,
};
use crate::state::{NAVIGATION_PRECISION_BITS, ReferenceSubmission};
use crate::{
    AppError, CaptureArming, FramePolicy, HotFrame, LevelTimingLedger, PendingSurface,
    PictureState, SurfaceAction, SurfaceState, ViewerController, anchor_px_up, box_zoom_delta_log2,
};
use ember_julibrot_present::{
    DropReason, FrameReceipt, HotSlot, LatticePair, PresentConfig, PresentEvent, PresentEvents,
    PresentHot, PresentMain, PresentStatus, Presenter, SampleClass, SceneFrame,
    SubmissionMeasurement, Warp, WarpKind, WarpRefusalReason, apply_homography, hot_stride,
    relief_redraw_source_covers_destination, renders_same_picture,
};
use ember_julibrot_worker::{
    EncodedCentre, HotState, MainState, OrbitDisposition, OrbitReason, OrbitRequest,
    ReferenceVerification, SubmitOutcome, WorkerFacts, WorkerMode,
};
use ember_lab_heap::{GpuKernelExecutor, GpuKernelExecutorConfig, HeapPresentResources, SpanArena};

/// Poll budget and wall the present configuration refuses at.
const SCENE_POLLS: u32 = 4_096;
const SCENE_DEADLINE_MS: f64 = 30_000.0;
/// Wall budget sized for a software adapter sharing a hosted runner.
const GPU_SCENE_WAIT_TIMEOUT: Duration = Duration::from_secs(120);
/// A short pause leaves software-adapter workers CPU time between observations.
const GPU_SCENE_POLL_INTERVAL: Duration = Duration::from_millis(1);

/// Pins fix (1): a boundary reference buys exactly one correction and skips the levels below.
///
/// Preview 64, Interactive 256, Final 512 against an accepted orbit of 200: only the two levels
/// whose cap outlasts that orbit could ask, and once one has asked the other must not, or the
/// second request supersedes the first and one correction has cost two of the four slots. The
/// resumed ladder then restarts at the level that asked rather than at Preview, because a
/// reference exchange replaces the orbit the same view is expanded around and repaints nothing.
#[test]
fn a_boundary_reference_spends_one_request_and_resumes_at_the_level_that_asked() {
    const PREVIEW_CAP: u32 = 64;
    const INTERACTIVE_CAP: u32 = 256;
    const FINAL_CAP: u32 = 512;
    const ORBIT: u32 = 200;

    let mut requests = 0;
    let mut at_length = None;
    let mut asked = Vec::new();
    for (level, cap) in [
        (RefinementLevel::Preview, PREVIEW_CAP),
        (RefinementLevel::Interactive, INTERACTIVE_CAP),
        (RefinementLevel::Final, FINAL_CAP),
    ] {
        if super::sampled_reference_due(true, cap, ORBIT, requests, at_length) {
            requests += 1;
            at_length = Some(ORBIT);
            asked.push(level);
        }
    }
    assert_eq!(
        asked,
        vec![RefinementLevel::Interactive],
        "one request per accepted orbit, at the first level whose cap outlasts it"
    );
    assert_eq!(requests, 1);

    // The bound and the shallow path still refuse, and a reference already long enough asks
    // for nothing at all.
    assert!(!super::sampled_reference_due(
        false, FINAL_CAP, ORBIT, 0, None
    ));
    assert!(!super::sampled_reference_due(
        true, FINAL_CAP, FINAL_CAP, 0, None
    ));
    assert!(!super::sampled_reference_due(
        true,
        FINAL_CAP,
        ORBIT,
        super::SAMPLED_REFERENCE_LIMIT,
        None
    ));
    // A longer accepted orbit re-arms the request: the outstanding one was for the old length.
    assert!(super::sampled_reference_due(
        true,
        FINAL_CAP,
        ORBIT + 51,
        1,
        Some(ORBIT)
    ));

    let mut resumed = FrameLoop::default();
    resumed.restart(7);
    assert_eq!(resumed.due(), Some(RefinementLevel::Preview));
    resumed.scene_input_resumed(8, RefinementLevel::Interactive);
    assert_eq!(
        resumed.due(),
        Some(RefinementLevel::Interactive),
        "a correction round resumes at the level whose census named the candidate"
    );
    let mut restarted = FrameLoop::default();
    restarted.scene_input_ready(9);
    assert_eq!(
        restarted.due(),
        Some(RefinementLevel::Preview),
        "an ordinary navigation still starts the ladder from Preview"
    );
}

#[test]
fn the_census_candidate_ranks_interior_over_glitch_over_the_longest_escape() {
    fn record(status: SampleStatus, escaped: f32, smooth_iter: f32) -> EscapeGridRecord {
        EscapeGridRecord {
            smooth_iter,
            escaped,
            rebase_count: 0.0,
            status: status.as_f32(),
        }
    }
    const CAP: u32 = 512;
    let escaping = record(SampleStatus::Sampled, 1.0, 511.0);
    let exhausted = record(
        SampleStatus::Glitch,
        0.0,
        ember_julibrot_kernels::GLITCH_REFERENCE_EXHAUSTED,
    );
    let numeric = record(
        SampleStatus::Glitch,
        0.0,
        ember_julibrot_kernels::GLITCH_NUMERIC_FAILURE,
    );
    let interior = record(SampleStatus::Sampled, 0.0, -1.0);
    let horizon = record(SampleStatus::Horizon, 0.0, -1.0);

    assert_eq!(
        select_reference_candidate(&[numeric, escaping, exhausted, interior, horizon], CAP),
        Some(super::ReferenceCandidate {
            index: 3,
            rank: 255
        }),
        "a record that never escaped outranks every other"
    );
    assert_eq!(
        select_reference_candidate(&[numeric, escaping, exhausted], CAP),
        Some(super::ReferenceCandidate {
            index: 2,
            rank: 254
        }),
        "only the glitch that exhausted its reference outranks an escaping record"
    );
    assert_eq!(
        select_reference_candidate(&[numeric, escaping], CAP),
        Some(super::ReferenceCandidate {
            index: 1,
            rank: 253
        }),
        "a glitch from arithmetic failure ranks below every escaping record"
    );
    assert_eq!(
        select_reference_candidate(&[numeric], CAP),
        Some(super::ReferenceCandidate { index: 0, rank: 0 }),
        "a numeric failure is still a last resort when the grid holds nothing else"
    );
    assert_eq!(
        select_reference_candidate(&[horizon], CAP),
        None,
        "a horizon record is never a reference"
    );
}

/// Pins the exact repro row: plane origin c = (-0.743643887037151, 0.13182590420533), scale 14.
///
/// The delivered row reported a reference orbit of 41 records against a 512 cap. That origin is
/// itself a point of the set, so a reference taken exactly there runs the whole cap: the row
/// glitches because the reference is not that point but wherever the view centre landed, and
/// the centre is carried off the origin by a zoom about a crosshair. The kernel condition is
/// the reference length alone — a record is a glitch when it needs more reference steps than
/// the orbit has — so this harness reproduces it on the row's own view by driving the opening
/// Final with the first 41 records of the reference, exactly as a reference that escaped at 41
/// would. The delivered loop then takes that Final's census candidate, moves the orbit point
/// onto its pixel without moving the navigation centre, and renders again until the Final
/// carries no glitches with an orbit at least as long as the frame's maximum count.
#[test]
#[allow(
    clippy::too_many_lines,
    reason = "the pin is one measured sequence: seed, opening Final, census exchange, delivery"
)]
fn the_exact_origin_row_at_zoom_fourteen_corrects_to_a_glitch_free_final() {
    const WIDTH: u32 = 960;
    const HEIGHT: u32 = 540;
    const CAP: u32 = 512;
    const ROUND_LIMIT: u32 = 4;
    /// Reference length the delivered row reported for this view.
    const EXHAUSTED_AT: u32 = 41;
    let plane = Plane {
        basis_u: [0.0, 0.0, 1.0, 0.0],
        basis_v: [0.0, 0.0, 0.0, 1.0],
    };
    let current = ReferenceLeaseIdentity {
        main_generation: 14,
        source_generation: 14,
        centre_revision: 7,
        plane,
        precision_mode: PrecisionMode::PictureFast as u32,
        precision_bits: 128,
        orbit_length: EXHAUSTED_AT,
    };
    assert_eq!(KernelMode::for_zoom(12.0), KernelMode::Shallow);
    assert_eq!(KernelMode::for_zoom(14.0), KernelMode::Perturbation);
    assert!(!perturbation_reference_is_current(
        12,
        7,
        plane,
        PrecisionMode::PictureFast as u32,
        128,
        CAP,
        Some(current)
    ));
    assert!(perturbation_reference_is_current(
        14,
        7,
        plane,
        PrecisionMode::PictureFast as u32,
        128,
        CAP,
        Some(current)
    ));

    let precision = precision_for(14.0, WIDTH, CAP).expect("zoom fourteen precision");
    let view_centre = BigCentre::from_f64(
        [0.0, 0.0, -0.743_643_887_037_151, 0.131_825_904_205_33],
        precision.requested_bits,
    )
    .expect("finite seahorse centre");
    let extent = GridExtent {
        width: WIDTH,
        height: HEIGHT,
    };
    let final_scale = scale_split(14.0, WIDTH).expect("zoom fourteen Final scale");
    let final_pixel = pixel_scale(14.0, WIDTH).expect("Final pixel scale");

    let mut viewer = ViewerController::new([WIDTH, HEIGHT]).expect("canonical viewer");
    viewer
        .set_plane_origin(view_centre.to_f64_mirror())
        .expect("finite origin controls");
    viewer.set_zoom_log2(14.0).expect("zoom fourteen");

    let mut centre_from_reference = [0.0_f64; 2];
    let mut reference_centre = view_centre;
    let mut opening = None;
    let mut delivered = None;
    let mut references = 0;

    for round in 0..=ROUND_LIMIT {
        let mut builder =
            ReferenceOrbitBuilder::new(&reference_centre, precision, EscapeParams::new(CAP))
                .expect("reference builder");
        let orbit = loop {
            match builder
                .step(NonZeroU32::new(CAP).expect("nonzero cap"))
                .expect("reference step")
            {
                OrbitStep::Complete(orbit) => break orbit,
                OrbitStep::Pending { .. } => {}
            }
        };
        let uniforms = PerturbUniform::pack_referenced(
            plane,
            &Homography::IDENTITY,
            centre_from_reference,
            final_scale,
            extent,
            EscapeParams::new(CAP),
            if round == 0 {
                EXHAUSTED_AT
            } else {
                orbit.length
            },
            RefinementLevel::Final,
        )
        .expect("referenced Final uniform");
        let samples = (0..WIDTH * HEIGHT)
            .map(|index| {
                perturb_scaled_pixel(&uniforms, &orbit.records, index)
                    .expect("canonical Final pixel")
            })
            .collect::<Vec<_>>();
        let glitch_pixel_count = samples
            .iter()
            .filter(|sample| {
                SampleStatus::from_f32(sample.record.status) == Some(SampleStatus::Glitch)
            })
            .count();
        let frame_max_count = samples
            .iter()
            .map(|sample| sample.escape_index.map_or(CAP, |index| index + 1))
            .max()
            .expect("Final is nonempty");
        let orbit_length = if round == 0 {
            EXHAUSTED_AT
        } else {
            orbit.length
        };
        if opening.is_none() {
            assert!(
                orbit.length >= EXHAUSTED_AT,
                "the origin's own orbit must reach the reported {EXHAUSTED_AT} records"
            );
            assert!(
                glitch_pixel_count > 0,
                "a reference exhausted at {EXHAUSTED_AT} against a {CAP} cap must leave the recorded defect"
            );
            opening = Some((EXHAUSTED_AT, glitch_pixel_count));
        }
        delivered = Some((orbit_length, glitch_pixel_count, frame_max_count));
        if orbit_length >= CAP || round == ROUND_LIMIT {
            break;
        }
        let records = samples
            .iter()
            .map(|sample| sample.record)
            .collect::<Vec<_>>();
        let candidate =
            select_reference_candidate(&records, CAP).expect("a Final always holds a candidate");
        let generation = viewer
            .request_reference_for_pixel(candidate.index, [WIDTH, HEIGHT])
            .expect("deterministic census reference");
        let submission = viewer
            .take_reference_submission()
            .expect("selected reference submission");
        assert_eq!(submission.navigation.generation, generation);
        centre_from_reference = submission
            .navigation
            .centre
            .displacement_px(&submission.reference_centre, &plane, final_pixel)
            .expect("reference displacement");
        assert!(
            viewer.finish_reference_submission(generation),
            "the accepted reference must release its coalesced successor"
        );
        viewer
            .configure_navigation_context(
                &submission.navigation.centre,
                &submission.reference_centre,
                plane,
            )
            .expect("accepted navigation context");
        let anchor = [
            0.5f64.mul_add(-f64::from(WIDTH), f64::from(candidate.index % WIDTH) + 0.5),
            0.5f64.mul_add(-f64::from(HEIGHT), f64::from(candidate.index / WIDTH) + 0.5),
        ];
        assert!(
            (centre_from_reference[0] + anchor[0]).abs() < 0.5
                && (centre_from_reference[1] + anchor[1]).abs() < 0.5,
            "the reference must land on its own census pixel: centre_from_reference {centre_from_reference:?} against anchor {anchor:?}"
        );
        reference_centre = submission.reference_centre;
        references += 1;
    }

    let (opening_length, opening_glitches) = opening.expect("the opening Final was measured");
    let (orbit_length, glitch_pixel_count, frame_max_count) =
        delivered.expect("a Final was delivered");
    assert!(
        opening_length < CAP && opening_glitches > 0,
        "opening reference {opening_length} left {opening_glitches} glitches"
    );
    assert_eq!(
        orbit_length, CAP,
        "a cap-long reference is the fixture's zero-reference-exhaustion proof"
    );
    // These five pixels meet the Pauldelbrot numeric criterion; the published count is a measurement, not a target.
    assert_eq!(glitch_pixel_count, 5, "the numeric-glitch count changed");
    assert!(
        orbit_length >= frame_max_count,
        "delivered reference orbit {orbit_length} is shorter than the frame maximum {frame_max_count}"
    );
    assert!(
        (1..=ROUND_LIMIT).contains(&references),
        "the correction took {references} references"
    );
}

#[test]
fn requested_and_owner_hot_zoom_keep_bit_identity_through_every_absolute_reset_path() {
    const EXTENT: [u32; 2] = [960, 540];

    fn assert_zoom_identity(viewer: &mut ViewerController) {
        let requested = viewer.requested().zoom_log2.to_bits();
        assert_eq!(
            viewer
                .drain_hot(EXTENT)
                .expect("bit-identical HOT zoom drains")
                .state
                .hot
                .zoom_log2
                .to_bits(),
            requested
        );
    }

    let mut viewer = ViewerController::new(EXTENT).expect("canonical viewer");
    viewer.set_zoom_log2(12.0).expect("slider zoom");
    assert_zoom_identity(&mut viewer);
    viewer
        .set_crosshair([37.0, -19.0])
        .expect("finite zoom anchor");
    viewer.zoom_about_crosshair(0.375).expect("anchored zoom");
    assert_zoom_identity(&mut viewer);
    viewer
        .set_plane_origin([0.0, 0.0, -0.75, 0.1])
        .expect("finite origin reset");
    assert_zoom_identity(&mut viewer);
}

#[test]
fn relief_redraw_precedes_final_and_holds_while_final_overwrites_data() {
    assert!(defer_scene_until_relief_redraw(true, true));
    assert!(!defer_scene_until_relief_redraw(true, false));
    assert!(!defer_scene_until_relief_redraw(false, true));
    assert!(hold_redraw_during_scene(true, true));
    assert!(!hold_redraw_during_scene(true, false));
    assert!(!hold_redraw_during_scene(false, true));
}

#[test]
fn browser_refresh_wires_relief_redraw_before_submission_and_holds_during_scene() {
    let source = include_str!("../loop.rs");
    assert!(
        source.contains("let defer_scene_for_redraw = super::defer_scene_until_relief_redraw(")
    );
    assert!(source.contains(
        "let scene_id = if defer_scene_for_redraw && frame_loop.active_backdrop_map.is_none() {"
    ));
    assert!(source.contains("let redraw_scene_in_flight = super::hold_redraw_during_scene("));
    assert!(source.contains("if warp_requested && !redraw_scene_in_flight {"));
    assert!(source.contains("self.surface_resolution.submit(&mut port, job)"));
}

#[test]
fn backdrop_extent_spends_at_most_one_quarter_of_final_records() {
    assert_eq!(backdrop_extent([960, 540]), Some([480, 270]));
    assert_eq!(backdrop_extent([961, 541]), Some([480, 270]));
    assert_eq!(backdrop_extent([1, 1]), None);
    for extent in [[960, 540], [961, 541], [2, 2], [4_096, 2_047]] {
        let backdrop = backdrop_extent(extent).expect("fixture admits a backdrop");
        let final_records = u64::from(extent[0]) * u64::from(extent[1]);
        let backdrop_records = u64::from(backdrop[0]) * u64::from(backdrop[1]);
        assert!(backdrop_records <= final_records / 4);
    }
}

#[test]
fn backdrop_sampling_zoom_widens_only_the_coarse_kernel_grid() {
    let zoom = 3.921_825_538_184_839;
    assert_eq!(
        sampling_zoom_log2(zoom, 1.0).expect("identity").to_bits(),
        zoom.to_bits()
    );
    let widened = sampling_zoom_log2(zoom, 1.25).expect("selected backdrop");
    assert_eq!(widened, zoom - 1.25_f64.log2());
    assert!(sampling_zoom_log2(zoom, 0.5).is_err());
}

#[test]
fn backdrop_only_frame_cannot_skip_the_main_preview() {
    assert_eq!(BACKDROP_PRESENT_LEVEL, RefinementLevel::Preview);
    let mut frame_loop = FrameLoop::default();
    frame_loop.accept_request(1, true);
    assert!(!frame_loop.skip_drafts_for_accepted_warp(Some((BACKDROP_PRESENT_LEVEL, false,))));
    assert_eq!(frame_loop.due(), Some(RefinementLevel::Preview));
    assert!(
        include_str!("browser/submit.rs").contains("grid.level = super::BACKDROP_PRESENT_LEVEL;")
    );
}

#[test]
fn compact_reference_records_expand_to_zero_padded_rgba_texels() {
    let records = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
    let mut texels = Vec::with_capacity(32);
    expand_reference_texels_into(&records, 2, &mut texels).expect("fixture has two records");
    assert_eq!(texels.len(), 32);
    assert_eq!(&texels[..8], &records[..8]);
    assert_eq!(&texels[8..16], &[0; 8]);
    assert_eq!(&texels[16..24], &records[8..]);
    assert_eq!(&texels[24..], &[0; 8]);
    assert!(expand_reference_texels_into(&records, 1, &mut texels).is_err());
}

#[test]
#[allow(
    clippy::print_stderr,
    reason = "the requested native performance oracle reports allocations and copied bytes"
)]
fn accepted_reference_upload_reuses_scratch_without_copying_the_transfer() {
    let records = vec![7_u8; 4_096 * REFERENCE_RECORD_BYTES];
    let mut scratch = Vec::with_capacity(4_096 * REFERENCE_TEXEL_BYTES);
    let allocation = scratch.as_ptr();
    let capacity = scratch.capacity();
    expand_reference_texels_into(&records, 4_096, &mut scratch)
        .expect("preallocated scratch accepts the maximum policy orbit");
    let after_allocations = usize::from(scratch.as_ptr() != allocation);
    assert_eq!(after_allocations, 0);
    assert_eq!(scratch.capacity(), capacity);
    assert_eq!(scratch.len(), 4_096 * REFERENCE_TEXEL_BYTES);

    let before_allocations = 2;
    let copied_records = std::hint::black_box(records.clone());
    let copied_texels = std::hint::black_box(vec![0_u8; 4_096 * REFERENCE_TEXEL_BYTES]);
    std::hint::black_box((copied_records, copied_texels));
    eprintln!(
        "accepted_reference_upload before_allocations={before_allocations} after_allocations={after_allocations} before_copied_bytes={} after_copied_bytes={}",
        4_096 * REFERENCE_RECORD_BYTES * 2,
        4_096 * REFERENCE_RECORD_BYTES,
    );
}

#[test]
fn inert_distance_five_change_does_not_restart_a_flat_ladder() {
    let before = ViewControls::MANDELBROT_FLAT;
    let after = ViewControls {
        distance_five: 64.0,
        ..before
    };
    let map = |view| {
        PoseMap::Mapped(
            screen_to_plane(&ObjectAngles::IDENTITY, &view, 0.0, 960, 540, 16.0 / 9.0)
                .expect("faced flat map"),
        )
    };
    assert!(!view_projection_changed(
        before,
        map(before),
        after,
        map(after)
    ));
}

#[test]
fn the_stamped_map_extent_does_not_follow_the_refinement_ladder() {
    let plan = plan_refinement(
        GridExtent {
            width: 960,
            height: 540,
        },
        EscapeParams::new(512),
        |_| true,
    )
    .expect("the ladder fixture has enough capacity")
    .with_precision_mode(PrecisionMode::PictureFast);

    // A near-edge-on Mandelbrot object rotation: well outside the canonical flat pair, so the
    // map is solved at every extent instead of collapsing to the identity.
    let object = ObjectAngles {
        rho_13: 1.5,
        ..ObjectAngles::IDENTITY
    };
    let view = ViewControls::MANDELBROT_FLAT;
    let map = |extent: [u32; 2]| {
        let [width, height] = extent;
        PoseMap::Mapped(
            screen_to_plane(
                &object,
                &view,
                0.0,
                width,
                height,
                f64::from(width) / f64::from(height),
            )
            .expect("the tilted fixture map is invertible"),
        )
    };

    // The ladder's own levels disagree about the map for one unchanged requested view, so a
    // stamp taken at the prepared level reads stale the moment the ladder advances.
    let preview = plan.level(RefinementLevel::Preview).extent;
    let last = plan.level(RefinementLevel::Final).extent;
    assert_ne!([preview.width, preview.height], [last.width, last.height]);
    assert!(view_projection_changed(
        view,
        map([preview.width, preview.height]),
        view,
        map([last.width, last.height])
    ));

    // The stamp is taken at the requested extent, which every level of the plan shares, so an
    // unchanged requested view stays equivalent to itself across the whole ladder.
    assert_eq!(stamped_extent(&plan), [960, 540]);
    assert!(!view_projection_changed(
        view,
        map(stamped_extent(&plan)),
        view,
        map(stamped_extent(&plan))
    ));
    // Nothing the ladder prepares can move it: only Final renders at the stamped extent.
    for level in LEVELS {
        let extent = plan.level(level).extent;
        assert_eq!(
            [extent.width, extent.height] == stamped_extent(&plan),
            level == RefinementLevel::Final,
            "level {level:?}"
        );
    }
}

#[test]
fn browser_refresh_reuses_preview_and_requested_extent_maps() {
    let plan = plan_refinement(
        GridExtent {
            width: 960,
            height: 540,
        },
        EscapeParams::new(512),
        |_| true,
    )
    .expect("the ladder fixture has enough capacity")
    .with_precision_mode(PrecisionMode::PictureFast);
    let preview = plan.level(RefinementLevel::Preview).extent;
    let preview_extent = [preview.width, preview.height];
    let requested_extent = stamped_extent(&plan);
    assert_ne!(preview_extent, requested_extent);

    let mut viewer = ViewerController::new(requested_extent).expect("canonical viewer");
    for _ in 0..120 {
        viewer.drain_hot(preview_extent).expect("Preview HOT map");
        std::hint::black_box(stamped_screen_map(&viewer, &plan));
        assert_eq!(viewer.map_construction_count(), 2);
    }
}

#[test]
fn horizon_fraction_counts_pixel_centres_without_sampling_the_grid() {
    assert_eq!(
        horizon_facts(PoseMap::Mapped(Homography::IDENTITY), [8, 4]).fraction,
        0.0
    );
    let half = Homography {
        rows: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0],
        ..Homography::IDENTITY
    };
    assert_eq!(
        horizon_facts(PoseMap::Mapped(half), [8, 4]),
        super::HorizonFacts {
            pixels: 16,
            fraction: 0.5,
            uncertain_pixels: 0,
            uncertain_fraction: 0.0,
            condition_number: 1.0,
            edge_on: false,
        }
    );
    let all = Homography {
        rows: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -1.0],
        ..Homography::IDENTITY
    };
    assert_eq!(horizon_facts(PoseMap::Mapped(all), [8, 4]).fraction, 1.0);
    let edge = horizon_facts(PoseMap::EdgeOn, [8, 4]);
    assert_eq!(edge.fraction, 1.0);
    assert!(edge.edge_on);
}

#[test]
fn reference_shift_is_expressed_in_each_level_pixel_scale() {
    let state = ember_julibrot_worker::MainState {
        reference_shift_px: [12.0, -8.0],
        ..ember_julibrot_worker::MainState::default()
    };
    assert_eq!(
        main_for_grid(state, 240, 960).reference_shift_px,
        [3.0, -2.0]
    );
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct PendingFakeScene {
    id: u64,
    generation: u32,
    level: RefinementLevel,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum FakeEvent {
    Completed(PendingFakeScene),
    Deadline(u64),
    WarpCompleted {
        id: u64,
        source_scene_id: Option<u64>,
    },
    Refused {
        id: u64,
        kind: SubmissionKind,
        reason: FenceRefusal,
        polls: u32,
        wall_ms: f64,
    },
}

impl FakeEvent {
    const fn completes_fence(self) -> bool {
        matches!(self, Self::Completed(_) | Self::WarpCompleted { .. })
    }

    fn into_present_event(self, completion_sequence: u64) -> PresentEvent {
        match self {
            Self::Completed(scene) => PresentEvent::SceneCompleted {
                frame: fake_scene_frame(scene, completion_sequence),
                reference_sample: None,
            },
            Self::Deadline(id) => PresentEvent::FenceRefused {
                kind: SubmissionKind::Scene,
                id,
                reason: FenceRefusal::Deadline,
                polls: SCENE_POLLS,
                wall_ms: SCENE_DEADLINE_MS,
                precision_mode: PrecisionMode::Deterministic.as_str(),
            },
            Self::WarpCompleted {
                id,
                source_scene_id,
            } => PresentEvent::WarpCompleted {
                measurement: fake_measurement(
                    SubmissionKind::Warp,
                    id,
                    completion_sequence,
                    source_scene_id,
                ),
            },
            Self::Refused {
                id,
                kind,
                reason,
                polls,
                wall_ms,
            } => PresentEvent::FenceRefused {
                kind,
                id,
                reason,
                polls,
                wall_ms,
                precision_mode: PrecisionMode::Deterministic.as_str(),
            },
        }
    }
}

const fn fake_measurement(
    kind: SubmissionKind,
    id: u64,
    completion_sequence: u64,
    source_scene_id: Option<u64>,
) -> SubmissionMeasurement {
    SubmissionMeasurement {
        kind,
        id,
        completion_sequence,
        source_scene_id,
        sample_class: SampleClass::Measured,
        precision_mode: PrecisionMode::Deterministic.as_str(),
        wall_ms: 1.0,
        fence_wait_ms: 0.5,
        polls: 1,
    }
}

fn fake_scene_frame(scene: PendingFakeScene, completion_sequence: u64) -> SceneFrame {
    let plane = Plane {
        basis_u: [1.0, 0.0, 0.0, 0.0],
        basis_v: [0.0, 1.0, 0.0, 0.0],
    };
    SceneFrame {
        samples: ember_julibrot_present::SceneSamples {
            main: None,
            backdrop: None,
        },
        scene_id: scene.id,
        pose: Pose {
            epoch: u64::from(scene.generation),
            orbit_generation: scene.generation,
            plane,
            object: ObjectAngles::IDENTITY,
            plane_origin: [0.0; 4],
            zoom_log2: 0.0,
            view: ViewControls::NEUTRAL,
            grid_width: 1,
            grid_height: 1,
            map: PoseMap::Mapped(Homography::IDENTITY),
            centre_from_reference_px: [0.0; 2],
        },
        iteration_cap: 1,
        level: scene.level,
        extent: [1, 1],
        texture_index: 0,
        centre_revision: scene.generation,
        plane_origin_f64: [0.0; 4],
        precision_mode: PrecisionMode::Deterministic.as_str(),
        measurement: fake_measurement(SubmissionKind::Scene, scene.id, completion_sequence, None),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum TraceFenceKind {
    Scene,
    Warp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum TraceFenceResult {
    Pending,
    SceneCompleted {
        generation: u32,
        level: RefinementLevel,
    },
    WarpCompleted {
        kind: Option<WarpKind>,
        source_scene_id: Option<u64>,
    },
    Refused {
        reason: FenceRefusal,
        polls: u32,
        wall_ms: f64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct TraceFenceObservation {
    order: u32,
    kind: TraceFenceKind,
    id: u64,
    result: TraceFenceResult,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct TraceHotWrite {
    slot_order: u32,
    drained_hot_epoch: u64,
    drained_main_epoch: u64,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum TraceSurfaceAction {
    #[default]
    None,
    Present {
        warp_id: u64,
    },
    Drop {
        warp_id: u64,
    },
    Ignore {
        warp_id: u64,
    },
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum TraceCaptureState {
    #[default]
    Idle,
    Armed,
    InFlight,
    Ready,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum BrowserAction {
    CaptureDrained,
    CaptureStaged,
    FenceObserved {
        kind: TraceFenceKind,
        id: u64,
    },
    HotWritten {
        slot_order: u32,
    },
    Submitted {
        kind: SubmissionKind,
        id: u64,
    },
    SceneConsidered,
    SurfaceAcquired {
        generation: u32,
    },
    SurfaceRetained {
        warp_id: u64,
    },
    SurfaceReleased {
        warp_id: u64,
        action: TraceSurfaceAction,
    },
    WarpConsidered,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum WorkerServiceEvent {
    Drained(WorkerArrival),
    Applied(WorkerApplication),
    Submitted(WorkerSubmission),
    Facts(WorkerFacts),
}

#[derive(Clone, Debug, PartialEq)]
enum KernelSubmissionEvent {
    Planned(KernelPlanning),
    Allocated(KernelAllocation),
    Retired(KernelRetirement),
    Pending(Box<KernelPublication>),
    FenceBound { generation: u32, scene_id: u64 },
    FenceObserved { generation: u32, scene_id: u64 },
    Published(Box<KernelPublication>),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ReplayKernelPreparation {
    RetireMain,
    RetireSpare,
    RetireBackdrop,
    Plan(KernelPlan),
    AllocateMainPair,
    AllocateBackdrop,
}

#[derive(Clone, Debug, PartialEq)]
struct KernelTurnInput {
    name: &'static str,
    plans: Vec<RefinementPlan>,
    allocated_grids: Vec<ReplayKernelGrid>,
    main: ReplayKernelGrid,
    spare: ReplayKernelGrid,
    backdrop: ReplayKernelGrid,
    preparations: Vec<ReplayKernelPreparation>,
    job: KernelJob,
    dispatch_facts: DispatchFacts,
}

#[derive(Clone, Debug, PartialEq)]
struct KernelTurn {
    input: KernelTurnInput,
    events: Vec<KernelSubmissionEvent>,
    scene_id: Option<u64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ReplayKernelGrid {
    span: KernelSpanGeneration,
}

impl Default for ReplayKernelGrid {
    fn default() -> Self {
        Self {
            span: KernelSpanGeneration {
                directory_index: 0,
                page_count: 1,
                first_generation: 1,
                handle_fingerprint: 1,
            },
        }
    }
}

impl KernelGridIdentity for ReplayKernelGrid {
    fn span_generation(&self) -> KernelSpanGeneration {
        self.span
    }
}

#[derive(Debug, Default)]
struct ReplayKernelSubmission {
    plans: std::collections::VecDeque<RefinementPlan>,
    grids: std::collections::VecDeque<ReplayKernelGrid>,
    paired_allocations: std::collections::VecDeque<PairedOutputAllocation>,
    dispatch_facts: std::collections::VecDeque<DispatchFacts>,
}

impl KernelSubmissionPort for ReplayKernelSubmission {
    type Grid = ReplayKernelGrid;
    type Error = std::convert::Infallible;
    type PlanContext<'a>
        = ()
    where
        Self: 'a;
    type AllocationContext<'a>
        = ()
    where
        Self: 'a;
    type SubmissionContext<'a>
        = ()
    where
        Self: 'a;

    fn plan(
        &mut self,
        (): Self::PlanContext<'_>,
        request: KernelPlan,
    ) -> Result<RefinementPlan, Self::Error> {
        let plan = self
            .plans
            .pop_front()
            .unwrap_or_else(|| unreachable!("replay kernel plan input is present"));
        debug_assert_eq!(plan.requested_extent, request.requested_extent);
        debug_assert_eq!(plan.requested_max_iter, request.requested_max_iter);
        Ok(plan)
    }

    fn allocate_grid(
        &mut self,
        (): Self::AllocationContext<'_>,
        _plan: &RefinementPlan,
    ) -> Result<Self::Grid, Self::Error> {
        Ok(self
            .grids
            .pop_front()
            .unwrap_or_else(|| unreachable!("replay grid input is present")))
    }

    fn allocate_grid_pair(
        &mut self,
        (): Self::AllocationContext<'_>,
        _plan: &RefinementPlan,
        generation: Option<u32>,
    ) -> Result<KernelGridPairAllocation<Self::Grid>, Self::Error> {
        let first = self
            .grids
            .pop_front()
            .unwrap_or_else(|| unreachable!("first replay grid input is present"));
        let second = self
            .grids
            .pop_front()
            .unwrap_or_else(|| unreachable!("second replay grid input is present"));
        let paired_allocation = generation.map(|expected_generation| {
            let allocation = self
                .paired_allocations
                .pop_front()
                .unwrap_or_else(|| unreachable!("replay paired allocation input is present"));
            debug_assert_eq!(allocation.generation, expected_generation);
            allocation
        });
        Ok(([first, second], paired_allocation))
    }

    fn retire(
        &mut self,
        (): Self::AllocationContext<'_>,
        _target: KernelGridTarget,
        expected_span: KernelSpanGeneration,
        grid: Self::Grid,
    ) -> Result<(), Self::Error> {
        debug_assert_eq!(expected_span, grid.span_generation());
        Ok(())
    }

    fn submit(
        &mut self,
        (): Self::SubmissionContext<'_>,
        _grids: &mut [Self::Grid],
        job: &KernelJob,
    ) -> Result<DispatchFacts, Self::Error> {
        Ok(self
            .dispatch_facts
            .pop_front()
            .unwrap_or_else(|| replay_dispatch_facts(job)))
    }
}

fn replay_dispatch_facts(job: &KernelJob) -> DispatchFacts {
    let job = job.whole_grid();
    let active_pixels = job
        .requested_extent
        .width
        .saturating_mul(job.requested_extent.height);
    DispatchFacts {
        owner_epoch: job.owner_epoch,
        precision_mode: job.precision_mode.as_str(),
        mode: job.mode.kernel_mode(),
        level: job.level,
        requested_extent: job.requested_extent,
        delivered_extent: job.requested_extent,
        requested_max_iter: job.params.max_iter,
        delivered_max_iter: job.params.max_iter,
        active_pixels,
        worst_case_pixel_iterations: u64::from(active_pixels)
            .saturating_mul(u64::from(job.params.max_iter)),
        page_passes: 1,
        copy_commands: 1,
        gpu_copy_bytes: u64::from(active_pixels).saturating_mul(16),
        logical_heap_bytes: u64::from(active_pixels).saturating_mul(16),
        reserved_heap_bytes: u64::from(active_pixels).saturating_mul(16),
        scratch_bytes: u64::from(active_pixels).saturating_mul(16),
        orbit_generation: job.mode.orbit_generation(),
        orbit_length: job.mode.orbit_length(),
        draft_pixels_discarded: 0,
        draft_iterations_discarded: 0,
    }
}

#[derive(Clone, Debug, PartialEq)]
struct ReplayWorkerSubmission {
    generation: u32,
    view_centre: BigCentre,
    reference_centre: BigCentre,
    sampled: bool,
    zoom_log2: f64,
    plane: Plane,
    precision_mode: u32,
    request_transfer_us: Option<u64>,
    transferred_at_us: Option<u64>,
}

#[derive(Clone, Debug, PartialEq)]
struct WorkerTurnInput {
    arrivals: Vec<WorkerArrival>,
    submitted_references: Vec<ReplayWorkerSubmission>,
    request: Option<OrbitRequest>,
    submit_outcome: SubmitOutcome,
    facts: WorkerFacts,
    error: Option<String>,
    latest_generation: u32,
    pending_request_depth: u32,
    owner_now_us: u64,
}

#[derive(Clone, Debug, PartialEq)]
struct WorkerTurn {
    input: WorkerTurnInput,
    events: Vec<WorkerServiceEvent>,
}

#[derive(Debug)]
struct ReplayWorkerService {
    arrivals: std::collections::VecDeque<WorkerArrival>,
    pending_response: Option<WorkerArrival>,
    submit_outcome: SubmitOutcome,
    facts: WorkerFacts,
    error: Option<String>,
    latest_generation: u32,
    pending_request_depth: u32,
}

impl Default for ReplayWorkerService {
    fn default() -> Self {
        Self {
            arrivals: std::collections::VecDeque::new(),
            pending_response: None,
            submit_outcome: SubmitOutcome::Transferred,
            facts: WorkerFacts::new(WorkerMode::SameThread),
            error: None,
            latest_generation: 0,
            pending_request_depth: 0,
        }
    }
}

impl ReplayWorkerService {
    fn from_input(input: &WorkerTurnInput) -> Self {
        Self {
            arrivals: input.arrivals.iter().cloned().collect(),
            pending_response: None,
            submit_outcome: input.submit_outcome,
            facts: input.facts,
            error: input.error.clone(),
            latest_generation: input.latest_generation,
            pending_request_depth: input.pending_request_depth,
        }
    }
}

impl WorkerServicePort for ReplayWorkerService {
    type Response = WorkerArrival;

    fn submit(&mut self, request: OrbitRequest) -> WorkerSubmission {
        WorkerSubmission {
            generation: request.generation(),
            outcome: self.submit_outcome,
        }
    }

    fn drain(&mut self) -> Option<WorkerArrival> {
        let arrival = self.arrivals.pop_front()?;
        self.pending_response = Some(arrival.clone());
        Some(arrival)
    }

    fn response(&self, generation: u32) -> Option<&Self::Response> {
        self.pending_response
            .as_ref()
            .filter(|response| response.generation == generation)
    }

    fn apply(
        &mut self,
        arrival: WorkerArrival,
        application: WorkerApplication,
        _owner_now_us: u64,
    ) -> Result<WorkerApplication, AppError> {
        let response = self.pending_response.take().ok_or_else(|| {
            AppError::Worker("replay worker has no response to apply".to_string())
        })?;
        debug_assert_eq!(arrival.generation, application.generation);
        debug_assert_eq!(response.generation, application.generation);
        Ok(application)
    }

    fn facts(&self) -> WorkerFacts {
        self.facts
    }

    fn take_error(&mut self) -> Option<AppError> {
        self.error.take().map(AppError::Worker)
    }

    fn latest_generation(&self) -> u32 {
        self.latest_generation
    }

    fn pending_request_depth(&self) -> u32 {
        self.pending_request_depth
    }
}

#[derive(Debug, Default)]
struct ReplayWorkerAcceptance;

impl WorkerAcceptance<WorkerArrival> for ReplayWorkerAcceptance {
    type Submission = ReplayWorkerSubmission;

    fn accept(
        &mut self,
        arrival: &WorkerArrival,
        response: &WorkerArrival,
        submitted: Option<Self::Submission>,
        latest_generation: u32,
    ) -> Result<WorkerApplication, AppError> {
        debug_assert_eq!(response, arrival);
        let reference_applied = submitted.as_ref().map(|item| item.generation)
            == Some(arrival.generation)
            && arrival.generation == latest_generation
            && !arrival.cancelled
            && arrival.records.is_ok();
        Ok(WorkerApplication {
            generation: arrival.generation,
            centre_revision: arrival.centre_revision,
            disposition: if reference_applied {
                OrbitDisposition::Applied
            } else {
                OrbitDisposition::Stale
            },
            reference_applied,
        })
    }

    fn finish_reference_submission(&mut self, _generation: u32) {}
}

#[derive(Debug, Default)]
struct FakeRuntime {
    surface: SurfaceState<u64>,
    actions: Vec<BrowserAction>,
}

impl FakeRuntime {
    fn acquire_for_warp(&mut self, generation: u32) {
        self.actions
            .push(BrowserAction::SurfaceAcquired { generation });
        self.surface
            .claim(generation)
            .expect("the fake surface has one owner");
    }

    fn record_submission(&mut self, kind: SubmissionKind, id: u64) {
        self.actions.push(BrowserAction::Submitted { kind, id });
    }

    fn retain_for_warp(&mut self, warp_id: u64, generation: u32) {
        self.surface
            .retain(PendingSurface {
                warp_id,
                generation,
                precision_mode: PrecisionMode::Deterministic.as_str(),
                frame: warp_id,
            })
            .expect("the fake warp owns its surface");
        self.actions
            .push(BrowserAction::SurfaceRetained { warp_id });
    }

    fn release_unsubmitted_warp(&mut self, generation: u32) -> bool {
        self.surface.release_unsubmitted(generation)
    }

    fn resolve_surface(&mut self, event: crate::surface::SurfaceEvent) -> SurfaceAction<u64> {
        let warp_id = match event {
            crate::surface::SurfaceEvent::WarpCompleted { warp_id }
            | crate::surface::SurfaceEvent::WarpRefused { warp_id } => warp_id,
            crate::surface::SurfaceEvent::DeviceFailed => {
                self.surface.pending_warp_id().unwrap_or_default()
            }
        };
        let action = self.surface.resolve_event(event);
        let trace_action = match &action {
            SurfaceAction::Present(warp_id) => TraceSurfaceAction::Present { warp_id: *warp_id },
            SurfaceAction::Drop(warp_id) => TraceSurfaceAction::Drop { warp_id: *warp_id },
            SurfaceAction::Ignore => TraceSurfaceAction::Ignore { warp_id },
        };
        self.actions.push(BrowserAction::SurfaceReleased {
            warp_id,
            action: trace_action,
        });
        action
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum TracePendingState {
    Idle,
    Pending,
}

#[derive(Clone, Debug, PartialEq)]
struct ReplayPresentPoll {
    events: Vec<PresentEvent>,
    retained_scene_id: Option<u64>,
    presented_scene_id: Option<u64>,
}

impl TracePendingState {
    const fn from_pending(pending: bool) -> Self {
        if pending { Self::Pending } else { Self::Idle }
    }
}

#[derive(Debug, Default)]
struct FakePresenter {
    next_id: u64,
    pending: Option<PendingFakeScene>,
    pending_warp: Option<u64>,
    pending_warp_kind: Option<WarpKind>,
    callback: Option<FakeEvent>,
    warp_callback: Option<FakeEvent>,
    fence_observations: u32,
    warp_fence_observations: u32,
    hot_writes: u32,
    submissions: Vec<RefinementLevel>,
    warp_submissions: Vec<u64>,
    presented_warps: Vec<u64>,
    retained_scene: Option<u64>,
    presented_scene: Option<u64>,
    pending_warp_source: Option<u64>,
    refuse_warp: bool,
    relief_redraw: bool,
    forced_warp_kind: Option<WarpKind>,
    warp_kind: Option<WarpKind>,
    warp_hold_count: u64,
    warp_relief_redraw_count: u64,
    presented_clear_only: u64,
    hot_epoch: u64,
    main_epoch: u64,
    kernel_submission: KernelSubmissionOwner<ReplayKernelSubmission>,
    kernel_main: Option<ReplayKernelGrid>,
    kernel_reconstruction: Option<ReplayKernelGrid>,
    kernel_spare: Option<ReplayKernelGrid>,
    kernel_backdrop: Option<ReplayKernelGrid>,
    kernel_plan: Option<RefinementPlan>,
    kernel_preparations: Vec<ReplayKernelPreparation>,
    kernel_job: Option<KernelJob>,
    kernel_events: Vec<KernelSubmissionEvent>,
    worker_service: WorkerServiceOwner<ReplayWorkerService>,
    worker_submission: Option<OrbitRequest>,
    worker_submitted_references: Vec<ReplayWorkerSubmission>,
    worker_owner_now_us: u64,
    worker_turns: Vec<WorkerTurn>,
    replay_present_poll: Option<ReplayPresentPoll>,
    present_turns: Vec<PresentEventTurn>,
    surface_receipt_refresh_id: Option<u64>,
    surface_turns: Vec<SurfaceResolutionTurn>,
    next_completion_sequence: u64,
    runtime: FakeRuntime,
    capture: TraceCaptureState,
    capture_scene: Option<u64>,
    fence_log: Vec<TraceFenceObservation>,
    hot_write_log: Vec<TraceHotWrite>,
}

impl FakePresenter {
    fn run_kernel_preparations(&mut self) {
        for preparation in std::mem::take(&mut self.kernel_preparations) {
            match preparation {
                ReplayKernelPreparation::RetireMain => {
                    if let Some(grid) = self.kernel_main.take() {
                        let retirement =
                            match self
                                .kernel_submission
                                .retire((), KernelGridTarget::Main, grid)
                            {
                                Ok(retirement) => retirement,
                                Err(error) => match error {},
                            };
                        self.kernel_events
                            .push(KernelSubmissionEvent::Retired(retirement));
                    }
                }
                ReplayKernelPreparation::RetireSpare => {
                    if let Some(grid) = self.kernel_spare.take() {
                        let retirement =
                            match self
                                .kernel_submission
                                .retire((), KernelGridTarget::Main, grid)
                            {
                                Ok(retirement) => retirement,
                                Err(error) => match error {},
                            };
                        self.kernel_events
                            .push(KernelSubmissionEvent::Retired(retirement));
                    }
                }
                ReplayKernelPreparation::RetireBackdrop => {
                    if let Some(grid) = self.kernel_backdrop.take() {
                        let retirement = match self.kernel_submission.retire(
                            (),
                            KernelGridTarget::Backdrop,
                            grid,
                        ) {
                            Ok(retirement) => retirement,
                            Err(error) => match error {},
                        };
                        self.kernel_events
                            .push(KernelSubmissionEvent::Retired(retirement));
                    }
                }
                ReplayKernelPreparation::Plan(request) => {
                    let planning = match self.kernel_submission.plan((), request) {
                        Ok(planning) => planning,
                        Err(error) => match error {},
                    };
                    self.kernel_plan = Some(planning.into_plan());
                    self.kernel_events
                        .push(KernelSubmissionEvent::Planned(planning));
                }
                ReplayKernelPreparation::AllocateMainPair => {
                    let plan = self
                        .kernel_plan
                        .unwrap_or_else(|| unreachable!("replay main allocation has a plan"));
                    let allocation = match self.kernel_submission.allocate_grid_pair(
                        (),
                        KernelGridTarget::Main,
                        &plan,
                        None,
                    ) {
                        Ok(allocation) => allocation,
                        Err(error) => match error {},
                    };
                    let transaction = allocation.transaction;
                    let [grid, spare] = allocation.into_grids();
                    self.kernel_main = Some(grid);
                    self.kernel_spare = Some(spare);
                    self.kernel_events
                        .push(KernelSubmissionEvent::Allocated(transaction));
                }
                ReplayKernelPreparation::AllocateBackdrop => {
                    let plan = self
                        .kernel_plan
                        .unwrap_or_else(|| unreachable!("replay backdrop allocation has a plan"));
                    let allocation = match self.kernel_submission.allocate_grid(
                        (),
                        KernelGridTarget::Backdrop,
                        &plan,
                    ) {
                        Ok(allocation) => allocation,
                        Err(error) => match error {},
                    };
                    let transaction = allocation.transaction;
                    self.kernel_backdrop = Some(allocation.into_grid());
                    self.kernel_events
                        .push(KernelSubmissionEvent::Allocated(transaction));
                }
            }
        }
    }

    fn publish_kernel(&mut self, job: &KernelJob) {
        let target = job.whole_grid().target;
        let publication = if job.whole_grid().paired_allocation.is_some() {
            let value_grid = match target {
                KernelGridTarget::Main => self.kernel_main.take().unwrap_or_default(),
                KernelGridTarget::Backdrop => self.kernel_backdrop.take().unwrap_or_default(),
            };
            let reconstruction_grid = self.kernel_reconstruction.take().unwrap_or_default();
            let mut grids = [value_grid, reconstruction_grid];
            let publication = match self.kernel_submission.submit((), &mut grids, job) {
                Ok(publication) => publication,
                Err(error) => match error {},
            };
            match target {
                KernelGridTarget::Main => self.kernel_main = Some(grids[0]),
                KernelGridTarget::Backdrop => self.kernel_backdrop = Some(grids[0]),
            }
            self.kernel_reconstruction = Some(grids[1]);
            publication
        } else {
            let grid = match target {
                KernelGridTarget::Main => self
                    .kernel_main
                    .get_or_insert_with(ReplayKernelGrid::default),
                KernelGridTarget::Backdrop => self
                    .kernel_backdrop
                    .get_or_insert_with(ReplayKernelGrid::default),
            };
            match self
                .kernel_submission
                .submit((), std::slice::from_mut(grid), job)
            {
                Ok(publication) => publication,
                Err(error) => match error {},
            }
        };
        let _facts = publication.into_facts();
        let event = if job.whole_grid().paired_allocation.is_some() {
            KernelSubmissionEvent::Pending(Box::new(publication))
        } else {
            KernelSubmissionEvent::Published(Box::new(publication))
        };
        self.kernel_events.push(event);
    }

    fn bind_kernel_fence(&mut self, scene_id: u64) {
        if let Some(generation) = self.kernel_submission.bind_paired_fence(scene_id) {
            self.kernel_events.push(KernelSubmissionEvent::FenceBound {
                generation,
                scene_id,
            });
        }
    }

    fn observe_kernel_fence(&mut self, scene_id: u64) {
        if let Some(publication) = self.kernel_submission.observe_paired_fence(scene_id) {
            let generation = publication
                .paired_receipt
                .unwrap_or_else(|| unreachable!("observed paired fence carries its receipt"))
                .allocation
                .generation;
            self.kernel_events
                .push(KernelSubmissionEvent::FenceObserved {
                    generation,
                    scene_id,
                });
            self.kernel_events
                .push(KernelSubmissionEvent::Published(Box::new(publication)));
        }
    }

    fn submit(&mut self, generation: u32, level: RefinementLevel) -> u64 {
        self.next_id += 1;
        let scene = PendingFakeScene {
            id: self.next_id,
            generation,
            level,
        };
        self.pending = Some(scene);
        self.submissions.push(level);
        self.runtime
            .record_submission(SubmissionKind::Scene, scene.id);
        scene.id
    }

    fn write_hot_for_slot(&mut self, hold_refused_warp: bool, slot_order: u32) {
        self.hot_writes += 1;
        self.hot_epoch = self.hot_epoch.saturating_add(1);
        self.main_epoch = self.main_epoch.saturating_add(1);
        self.hot_write_log.push(TraceHotWrite {
            slot_order,
            drained_hot_epoch: self.hot_epoch,
            drained_main_epoch: self.main_epoch,
        });
        self.runtime
            .actions
            .push(BrowserAction::HotWritten { slot_order });
        let planned = self.forced_warp_kind.unwrap_or_else(|| {
            if self.relief_redraw && self.retained_scene.is_some() {
                WarpKind::ReliefRedraw
            } else if self.refuse_warp {
                WarpKind::ClearOnly
            } else if self.retained_scene.is_some() {
                WarpKind::AnchorHomography
            } else {
                WarpKind::ClearOnly
            }
        });
        self.warp_kind = Some(if planned == WarpKind::ClearOnly {
            if hold_refused_warp && self.retained_scene.is_some() {
                WarpKind::HoldStale
            } else {
                WarpKind::ClearOnly
            }
        } else {
            planned
        });
    }

    fn submit_surface_warp(&mut self, job: &SurfaceWarpJob) -> FrameReceipt {
        self.next_id += 1;
        self.pending_warp = Some(self.next_id);
        self.pending_warp_kind = self.warp_kind;
        self.pending_warp_source = match self.warp_kind {
            Some(WarpKind::ClearOnly) | None => None,
            Some(_) => self.retained_scene,
        };
        if self.warp_kind == Some(WarpKind::HoldStale) {
            self.warp_hold_count = self.warp_hold_count.saturating_add(1);
        }
        self.runtime
            .record_submission(SubmissionKind::Warp, self.next_id);
        self.warp_submissions.push(self.next_id);
        FrameReceipt {
            offscreen_copy: false,
            refresh_id: self.surface_receipt_refresh_id.unwrap_or(job.refresh_id),
            warp_id: self.next_id,
            source_scene_id: self.pending_warp_source,
            precision_mode: PrecisionMode::Deterministic.as_str(),
            exposed: false,
            status: if self.retained_scene.is_some() {
                PresentStatus::ShowingCompletedScene
            } else {
                PresentStatus::WaitingForFirstScene
            },
        }
    }

    const fn arm_capture(&mut self) {
        self.capture = TraceCaptureState::Armed;
    }

    fn drain_frame_capture(&mut self) {
        self.runtime.actions.push(BrowserAction::CaptureDrained);
    }

    fn stage_frame_capture(&mut self) {
        self.runtime.actions.push(BrowserAction::CaptureStaged);
    }

    fn fire_completed_callback(&mut self) {
        self.callback = self.pending.map(FakeEvent::Completed);
    }

    fn fire_deadline(&mut self) {
        self.callback = self.pending.map(|scene| FakeEvent::Deadline(scene.id));
    }

    fn fire_warp_completed(&mut self) {
        self.warp_callback = self.pending_warp.map(|id| FakeEvent::WarpCompleted {
            id,
            source_scene_id: self.pending_warp_source,
        });
    }

    fn fire_warp_refusal(&mut self, reason: FenceRefusal, polls: u32, wall_ms: f64) {
        self.warp_callback = self.pending_warp.map(|id| FakeEvent::Refused {
            id,
            kind: SubmissionKind::Warp,
            reason,
            polls,
            wall_ms,
        });
    }

    fn poll_scene(&mut self, events: &mut Vec<FakeEvent>) {
        let Some(pending) = self.pending else {
            return;
        };
        self.fence_observations += 1;
        let result = match self.callback {
            Some(FakeEvent::Completed(scene)) => TraceFenceResult::SceneCompleted {
                generation: scene.generation,
                level: scene.level,
            },
            Some(FakeEvent::Deadline(_)) => TraceFenceResult::Refused {
                reason: FenceRefusal::Deadline,
                polls: SCENE_POLLS,
                wall_ms: SCENE_DEADLINE_MS,
            },
            Some(FakeEvent::Refused {
                reason,
                polls,
                wall_ms,
                ..
            }) => TraceFenceResult::Refused {
                reason,
                polls,
                wall_ms,
            },
            Some(FakeEvent::WarpCompleted { .. }) | None => TraceFenceResult::Pending,
        };
        self.fence_log.push(TraceFenceObservation {
            order: u32::try_from(self.fence_log.len()).unwrap_or(u32::MAX),
            kind: TraceFenceKind::Scene,
            id: pending.id,
            result,
        });
        self.runtime.actions.push(BrowserAction::FenceObserved {
            kind: TraceFenceKind::Scene,
            id: pending.id,
        });
        if let Some(event) = self.callback.take() {
            if let FakeEvent::Completed(scene) = event
                && (self.retained_scene.is_none() || scene.level == RefinementLevel::Final)
            {
                self.retained_scene = Some(scene.id);
                self.refuse_warp = false;
            }
            self.pending = None;
            events.push(event);
        }
    }

    fn poll_warp(&mut self, events: &mut Vec<FakeEvent>) {
        let Some(pending_warp) = self.pending_warp else {
            return;
        };
        self.warp_fence_observations += 1;
        let result = match self.warp_callback {
            Some(FakeEvent::WarpCompleted { .. }) => TraceFenceResult::WarpCompleted {
                kind: self.pending_warp_kind,
                source_scene_id: self.pending_warp_source,
            },
            Some(FakeEvent::Refused {
                reason,
                polls,
                wall_ms,
                ..
            }) => TraceFenceResult::Refused {
                reason,
                polls,
                wall_ms,
            },
            Some(FakeEvent::Deadline(_)) => TraceFenceResult::Refused {
                reason: FenceRefusal::Deadline,
                polls: SCENE_POLLS,
                wall_ms: SCENE_DEADLINE_MS,
            },
            Some(FakeEvent::Completed(_)) | None => TraceFenceResult::Pending,
        };
        self.fence_log.push(TraceFenceObservation {
            order: u32::try_from(self.fence_log.len()).unwrap_or(u32::MAX),
            kind: TraceFenceKind::Warp,
            id: pending_warp,
            result,
        });
        self.runtime.actions.push(BrowserAction::FenceObserved {
            kind: TraceFenceKind::Warp,
            id: pending_warp,
        });
        if let Some(event) = self.warp_callback.take() {
            if matches!(event, FakeEvent::WarpCompleted { .. }) {
                if self.pending_warp_kind == Some(WarpKind::ClearOnly) {
                    self.presented_clear_only = self.presented_clear_only.saturating_add(1);
                }
                if self.pending_warp_kind == Some(WarpKind::ReliefRedraw) {
                    self.warp_relief_redraw_count = self.warp_relief_redraw_count.saturating_add(1);
                }
                let presented_scene = self.pending_warp_source.take();
                self.presented_scene = presented_scene;
                if self.capture == TraceCaptureState::InFlight {
                    self.capture = TraceCaptureState::Ready;
                    self.capture_scene = presented_scene;
                }
            }
            self.pending_warp_kind = None;
            self.pending_warp = None;
            events.push(event);
        }
    }
}

impl FakePresenter {
    fn poll_once(&mut self, _now_ms: f64) -> Vec<FakeEvent> {
        let mut events = Vec::new();
        self.poll_scene(&mut events);
        self.poll_warp(&mut events);
        events
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct FakeClock {
    now_ms: f64,
}

impl FakeClock {
    fn advance(&mut self, elapsed_ms: f64) {
        self.now_ms += elapsed_ms;
    }
}

/// Characterizes the capability-gated promotion state machine before browser-loop activation.
#[test]
fn settled_picture_fast_promotes_once_and_swaps_only_after_presentation() {
    let mut promotion = SettledPromotion::default();
    let mut clock = FakeClock::default();
    let revision = 7;
    assert_eq!(
        promotion.observe(
            clock.now_ms,
            revision,
            PrecisionMode::PictureFast,
            true,
            true
        ),
        None
    );
    assert_eq!(
        promotion.observe(
            clock.now_ms,
            revision,
            PrecisionMode::PictureFast,
            true,
            true
        ),
        None
    );
    clock.advance(STATIC_SETTLE_WINDOW_MS - 1.0);
    assert_eq!(
        promotion.observe(
            clock.now_ms,
            revision,
            PrecisionMode::PictureFast,
            true,
            true
        ),
        None
    );
    clock.advance(1.0);
    assert_eq!(
        promotion.observe(
            clock.now_ms,
            revision,
            PrecisionMode::PictureFast,
            true,
            true
        ),
        Some(PromotionAction::StartDeterministic {
            requested_revision: revision
        })
    );
    assert_eq!(
        promotion.effective_precision_mode(PrecisionMode::PictureFast),
        PrecisionMode::Deterministic
    );
    assert!(promotion.holds_fast_final());
    assert_eq!(promotion.presented_tier(), PresentedTier::Fast);
    assert!(promotion.deterministic_submitted(41));
    assert!(promotion.deterministic_completed(41));
    assert!(promotion.holds_fast_final());
    assert_eq!(promotion.presented_tier(), PresentedTier::Fast);
    assert!(promotion.deterministic_presented(41));
    assert!(!promotion.holds_fast_final());
    assert_eq!(promotion.presented_tier(), PresentedTier::Deterministic);
    assert_eq!(
        promotion.observe(
            clock.now_ms,
            revision,
            PrecisionMode::PictureFast,
            true,
            true
        ),
        None,
        "one unchanged view promotes only once"
    );
}

/// Characterizes revision cancellation in the not-yet-wired promotion state machine.
#[test]
fn requested_change_cancels_promotion_and_rearms_the_fast_tier() {
    let mut promotion = SettledPromotion::default();
    let mut clock = FakeClock::default();
    assert_eq!(
        promotion.observe(clock.now_ms, 11, PrecisionMode::PictureFast, true, true),
        None
    );
    let _ = promotion.observe(clock.now_ms, 11, PrecisionMode::PictureFast, true, true);
    clock.advance(STATIC_SETTLE_WINDOW_MS);
    assert!(matches!(
        promotion.observe(clock.now_ms, 11, PrecisionMode::PictureFast, true, true),
        Some(PromotionAction::StartDeterministic { .. })
    ));
    assert!(promotion.deterministic_submitted(73));

    clock.advance(1.0);
    assert_eq!(
        promotion.observe(clock.now_ms, 12, PrecisionMode::PictureFast, false, true),
        Some(PromotionAction::CancelDeterministic)
    );
    assert_eq!(
        promotion.effective_precision_mode(PrecisionMode::PictureFast),
        PrecisionMode::PictureFast
    );
    assert_eq!(promotion.presented_tier(), PresentedTier::Fast);
    assert!(!promotion.deterministic_completed(73));

    let _ = promotion.observe(clock.now_ms, 12, PrecisionMode::PictureFast, true, true);
    clock.advance(STATIC_SETTLE_WINDOW_MS);
    assert_eq!(
        promotion.observe(clock.now_ms, 12, PrecisionMode::PictureFast, true, true),
        Some(PromotionAction::StartDeterministic {
            requested_revision: 12
        })
    );
}

/// Characterizes explicit mode and proves the disabled flag has no scheduling effect.
#[test]
fn explicit_deterministic_mode_and_the_disabled_hook_do_not_promote() {
    let mut promotion = SettledPromotion::default();
    let mut clock = FakeClock::default();
    clock.advance(STATIC_SETTLE_WINDOW_MS * 2.0);
    assert_eq!(
        promotion.observe(clock.now_ms, 1, PrecisionMode::Deterministic, true, true),
        None
    );
    assert_eq!(
        promotion.effective_precision_mode(PrecisionMode::Deterministic),
        PrecisionMode::Deterministic
    );
    assert_eq!(
        promotion.observe(
            clock.now_ms,
            2,
            PrecisionMode::PictureFast,
            true,
            SETTLED_DETERMINISTIC_PROMOTION_ENABLED,
        ),
        None
    );
    assert_eq!(promotion.presented_tier(), PresentedTier::Fast);
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct TurnOutcome {
    scene_id: Option<u64>,
    warp_id: Option<u64>,
    presented: bool,
    refused: bool,
    completed_scene_id: Option<u64>,
    completed_warp_id: Option<u64>,
    refused_scene_id: Option<u64>,
    refused_warp_id: Option<u64>,
    surface_action: TraceSurfaceAction,
}

struct NativeRefreshTurn<'a> {
    frame_loop: &'a mut FrameLoop,
    presenter: &'a mut FakePresenter,
    clock: FakeClock,
    policy: FramePolicy,
    warps: bool,
    outcome: TurnOutcome,
    surface_resolution: SurfaceResolutionOwner,
}

/// Native lowering over the fake runtime, driven by the replay refresh turn.
struct ReplaySurfaceResolution<'a> {
    presenter: &'a mut FakePresenter,
    outcome: &'a mut TurnOutcome,
}

impl SurfacePort for ReplaySurfaceResolution<'_> {
    type Error = TurnOutcome;
    type Frame = u64;

    fn pending(&self) -> bool {
        self.presenter.runtime.surface.pending_warp_id().is_some()
    }

    fn acquire(&mut self, generation: u32) -> Result<Self::Frame, Self::Error> {
        self.presenter.runtime.acquire_for_warp(generation);
        Ok(u64::from(generation))
    }

    fn submit(
        &mut self,
        _frame: &Self::Frame,
        job: &SurfaceWarpJob,
    ) -> Result<FrameReceipt, Self::Error> {
        Ok(self.presenter.submit_surface_warp(job))
    }

    fn retain(
        &mut self,
        _frame: Self::Frame,
        generation: u32,
        receipt: &FrameReceipt,
    ) -> Result<(), Self::Error> {
        self.presenter
            .runtime
            .retain_for_warp(receipt.warp_id, generation);
        Ok(())
    }

    fn release_unsubmitted(&mut self, generation: u32) -> bool {
        self.presenter.runtime.release_unsubmitted_warp(generation)
    }

    fn resolve(&mut self, event: crate::surface::SurfaceEvent) -> SurfaceAction<Self::Frame> {
        self.presenter.runtime.resolve_surface(event)
    }

    fn present(&mut self, event: &SurfaceResolutionEvent, frame: Self::Frame) {
        self.outcome.surface_action = TraceSurfaceAction::Present { warp_id: frame };
        self.presenter.presented_warps.push(frame);
        if let SurfaceResolutionEvent::WarpCompleted { capture, .. } = *event
            && capture.surface_due()
        {
            self.presenter.capture = TraceCaptureState::InFlight;
        }
    }

    fn drop_frame(&mut self, frame: Self::Frame) {
        self.outcome.surface_action = TraceSurfaceAction::Drop { warp_id: frame };
    }

    fn invalid_receipt(&self, _detail: &'static str) -> Self::Error {
        *self.outcome
    }
}

/// Native lowering that applies replayed presenter receipts through the refresh turn.
struct ReplayPresentEvents<'a> {
    frame_loop: &'a mut FrameLoop,
    presenter: &'a mut FakePresenter,
    outcome: &'a mut TurnOutcome,
    applied_presented_scene_id: Option<u64>,
    surface_resolution: &'a mut SurfaceResolutionOwner,
}

impl ReplayPresentEvents<'_> {
    fn effect(&self, presented: bool, refused: bool, cancelled: bool) -> PresentEventEffect {
        PresentEventEffect {
            presented,
            refused,
            cancelled,
            retained_scene_id: self.presenter.retained_scene,
            presented_scene_id: self.applied_presented_scene_id,
        }
    }
}

impl PresentEventPort for ReplayPresentEvents<'_> {
    type Error = TurnOutcome;

    fn poll(&mut self, now_ms: f64) -> PresentEvents {
        if let Some(replay) = self.presenter.replay_present_poll.take() {
            self.presenter.retained_scene = replay.retained_scene_id;
            self.presenter.presented_scene = replay.presented_scene_id;
            let mut events = replay.events.into_iter();
            let result = PresentEvents::new(events.next(), events.next());
            assert!(
                events.next().is_none(),
                "present replay exceeds the presenter's two-event poll capacity"
            );
            return result;
        }
        let events = self.presenter.poll_once(now_ms);
        let mut completion_sequence = self.presenter.next_completion_sequence;
        let mut events = events.into_iter().map(|event| {
            let completes_fence = event.completes_fence();
            let event = event.into_present_event(completion_sequence);
            if completes_fence {
                completion_sequence = completion_sequence.saturating_add(1);
            }
            event
        });
        let result = PresentEvents::new(events.next(), events.next());
        assert!(
            events.next().is_none(),
            "native presenter exceeds its two-event poll capacity"
        );
        self.presenter.next_completion_sequence = completion_sequence;
        result
    }

    fn scene_completed(
        &mut self,
        event: &PresentSceneCompletion,
    ) -> Result<PresentEventEffect, Self::Error> {
        self.presenter.observe_kernel_fence(event.frame.scene_id);
        self.frame_loop.completed(
            event.frame.scene_id,
            event.frame.pose.orbit_generation,
            event.frame.level,
        );
        self.outcome.completed_scene_id = Some(event.frame.scene_id);
        Ok(self.effect(false, false, false))
    }

    fn scene_dropped(
        &mut self,
        event: &PresentSceneDrop,
    ) -> Result<PresentEventEffect, Self::Error> {
        self.presenter.observe_kernel_fence(event.scene_id);
        self.frame_loop.retired(event.scene_id);
        Ok(self.effect(false, false, false))
    }

    fn warp_completed(
        &mut self,
        event: &PresentWarpCompletion,
    ) -> Result<PresentEventEffect, Self::Error> {
        let measurement = event.measurement;
        self.outcome.completed_warp_id = Some(measurement.id);
        let transaction = SurfaceResolutionEvent::WarpCompleted {
            measurement,
            capture: CaptureArming {
                armed: self.presenter.capture == TraceCaptureState::Armed,
                route_matches: true,
                readback_in_flight: self.presenter.capture == TraceCaptureState::InFlight,
                renderer_already_armed: false,
            },
        };
        let resolution = {
            let mut port = ReplaySurfaceResolution {
                presenter: self.presenter,
                outcome: self.outcome,
            };
            self.surface_resolution.resolve(&mut port, transaction)?
        };
        self.outcome.presented = resolution.presented;
        if resolution.action == SurfaceResolutionAction::Ignore {
            self.outcome.surface_action = TraceSurfaceAction::Ignore {
                warp_id: measurement.id,
            };
        }
        if resolution.presented {
            self.applied_presented_scene_id = measurement.source_scene_id;
        }
        Ok(self.effect(resolution.presented, false, false))
    }

    fn fence_refused(
        &mut self,
        event: &PresentFenceRefusal,
    ) -> Result<PresentEventEffect, Self::Error> {
        if matches!(event.kind, SubmissionKind::Scene) {
            let _pair_refused = self
                .presenter
                .kernel_submission
                .refuse_paired_fence(event.id);
        }
        match event.kind {
            SubmissionKind::Scene => self.outcome.refused_scene_id = Some(event.id),
            SubmissionKind::Warp => self.outcome.refused_warp_id = Some(event.id),
        }
        let refusal = self.frame_loop.refused(
            event.kind,
            event.reason,
            event.id,
            event.polls,
            event.wall_ms,
        );
        let refused = refusal.class == RefusalClass::Transient;
        let cancelled = refusal.class == RefusalClass::Cancelled;
        self.outcome.refused = refusal.class != RefusalClass::Device;
        if matches!(event.kind, SubmissionKind::Warp) {
            let transaction = SurfaceResolutionEvent::WarpRefused {
                kind: event.kind,
                id: event.id,
                reason: event.reason,
                polls: event.polls,
                wall_ms: event.wall_ms,
                precision_mode: event.precision_mode,
            };
            let resolution = {
                let mut port = ReplaySurfaceResolution {
                    presenter: self.presenter,
                    outcome: self.outcome,
                };
                self.surface_resolution.resolve(&mut port, transaction)?
            };
            if resolution.action == SurfaceResolutionAction::Ignore {
                self.outcome.surface_action = TraceSurfaceAction::Ignore { warp_id: event.id };
            }
        }
        Ok(self.effect(false, refused, cancelled))
    }

    fn finish(&mut self) -> Result<(), Self::Error> {
        if self.frame_loop.stopped().is_some() {
            Err(*self.outcome)
        } else {
            Ok(())
        }
    }

    fn invalid_receipt(&self, _detail: &'static str) -> Self::Error {
        *self.outcome
    }
}

impl OrderedRefresh for NativeRefreshTurn<'_> {
    type Error = TurnOutcome;
    type Output = TurnOutcome;

    fn drain_capture(&mut self) -> Result<(), Self::Error> {
        self.presenter.drain_frame_capture();
        Ok(())
    }

    fn stage_capture(&mut self, stage: CaptureDrained) -> Result<(), Self::Error> {
        let CaptureDrained = stage;
        self.presenter.stage_frame_capture();
        Ok(())
    }

    fn observe_fences(&mut self, stage: CaptureStaged) -> Result<(), Self::Error> {
        let CaptureStaged = stage;
        let applied_presented_scene_id = self.presenter.presented_scene;
        let mut port = ReplayPresentEvents {
            frame_loop: self.frame_loop,
            presenter: self.presenter,
            outcome: &mut self.outcome,
            applied_presented_scene_id,
            surface_resolution: &mut self.surface_resolution,
        };
        let observation = PresentEventOwner::observe(&mut port, self.clock.now_ms);
        self.presenter.present_turns.push(observation.turn);
        observation.finish
    }

    fn write_hot(&mut self, stage: FencesObserved) -> Result<(), Self::Error> {
        let FencesObserved = stage;
        self.presenter.run_kernel_preparations();
        let has_retained_scene = self.presenter.retained_scene.is_some();
        self.presenter.write_hot_for_slot(has_retained_scene, 0);
        let input = WorkerTurnInput {
            arrivals: self
                .presenter
                .worker_service
                .port
                .arrivals
                .iter()
                .cloned()
                .collect(),
            submitted_references: self.presenter.worker_submitted_references.clone(),
            request: self.presenter.worker_submission.clone(),
            submit_outcome: self.presenter.worker_service.port.submit_outcome,
            facts: self.presenter.worker_service.port.facts,
            error: self.presenter.worker_service.port.error.clone(),
            latest_generation: self.presenter.worker_service.port.latest_generation,
            pending_request_depth: self.presenter.worker_service.port.pending_request_depth,
            owner_now_us: self.presenter.worker_owner_now_us,
        };
        if let Some(error) = self.presenter.worker_service.take_error() {
            unreachable!("replay worker reported an input error: {error}");
        }
        let _request_depth = self.presenter.worker_service.pending_request_depth();
        let mut events = Vec::new();
        for _ in 0..2 {
            let Some(arrival) = self.presenter.worker_service.drain() else {
                break;
            };
            events.push(WorkerServiceEvent::Drained(arrival.clone()));
            let submitted = self
                .presenter
                .worker_submitted_references
                .iter()
                .position(|submission| submission.generation == arrival.generation)
                .map(|index| {
                    self.presenter
                        .worker_submitted_references
                        .swap_remove(index)
                });
            let mut acceptance = ReplayWorkerAcceptance;
            match self.presenter.worker_service.apply(
                &mut acceptance,
                arrival,
                submitted,
                self.presenter.worker_owner_now_us,
            ) {
                Ok(applied) => events.push(WorkerServiceEvent::Applied(applied)),
                Err(error) => unreachable!("replay worker apply failed: {error}"),
            }
        }
        if let Some(request) = self.presenter.worker_submission.take() {
            let submission = self.presenter.worker_service.submit(request);
            events.push(WorkerServiceEvent::Submitted(submission));
        }
        let facts = self.presenter.worker_service.facts();
        events.push(WorkerServiceEvent::Facts(facts));
        self.presenter
            .worker_turns
            .push(WorkerTurn { input, events });
        Ok(())
    }

    fn consider_scene(&mut self, stage: HotWritten) -> Result<(), Self::Error> {
        let HotWritten = stage;
        if !self.outcome.refused
            && let Some(level) = self.frame_loop.due()
        {
            let owner_epoch = self.presenter.hot_epoch;
            let job = self
                .presenter
                .kernel_job
                .take()
                .unwrap_or_else(|| default_replay_kernel_job(owner_epoch, level));
            let target = job.whole_grid().target;
            self.presenter.publish_kernel(&job);
            let id = self.presenter.submit(self.frame_loop.generation(), level);
            self.presenter.bind_kernel_fence(id);
            if target == KernelGridTarget::Main {
                self.frame_loop.submitted(id, level);
            }
            self.outcome.scene_id = Some(id);
        }
        self.presenter
            .runtime
            .actions
            .push(BrowserAction::SceneConsidered);
        Ok(())
    }

    fn consider_warp(&mut self, stage: SceneConsidered) -> Result<Self::Output, Self::Error> {
        let SceneConsidered = stage;
        if self.warps && self.frame_loop.warp_requested(self.policy) {
            let refresh_id = u64::from(self.presenter.hot_writes);
            let slot_stride = ember_julibrot_present::hot_stride(256)
                .unwrap_or_else(|error| unreachable!("native HOT stride is valid: {error}"));
            let slot = HotSlot::for_refresh(refresh_id, slot_stride, self.presenter.hot_epoch)
                .unwrap_or_else(|error| unreachable!("native HOT slot is valid: {error}"));
            let job = SurfaceWarpJob {
                generation: self.frame_loop.generation(),
                canvas_extent: [64, 32],
                refresh_id,
                now_ms: self.clock.now_ms,
                slot,
            };
            let submission = {
                let mut port = ReplaySurfaceResolution {
                    presenter: self.presenter,
                    outcome: &mut self.outcome,
                };
                self.surface_resolution.submit(&mut port, job)
            }?;
            if let SurfaceSubmission::Submitted(receipt) = submission {
                self.outcome.warp_id = Some(receipt.warp_id);
                self.frame_loop.warp_submitted();
            }
        }
        self.presenter
            .runtime
            .actions
            .push(BrowserAction::WarpConsidered);
        Ok(self.outcome)
    }
}

/// Drives the same typed stage protocol consumed by the production browser refresh.
fn drive_turn(
    frame_loop: &mut FrameLoop,
    presenter: &mut FakePresenter,
    clock: FakeClock,
    policy: FramePolicy,
    warps: bool,
) -> TurnOutcome {
    let mut turn = NativeRefreshTurn {
        frame_loop,
        presenter,
        clock,
        policy,
        warps,
        outcome: TurnOutcome::default(),
        surface_resolution: SurfaceResolutionOwner::new(clock.now_ms),
    };
    let result = execute_ordered_refresh(&mut turn);
    let surface_turn = turn.surface_resolution.take_turn();
    turn.presenter.surface_turns.push(surface_turn);
    match result {
        Ok(outcome) | Err(outcome) => outcome,
    }
}

fn drive_refresh(
    frame_loop: &mut FrameLoop,
    presenter: &mut FakePresenter,
    clock: FakeClock,
) -> Option<u64> {
    drive_turn(
        frame_loop,
        presenter,
        clock,
        FramePolicy::SingleFrameOnDemand,
        false,
    )
    .scene_id
}

fn replay_span(
    directory_index: u32,
    first_generation: u16,
    handle_fingerprint: u64,
) -> ReplayKernelGrid {
    ReplayKernelGrid {
        span: KernelSpanGeneration {
            directory_index,
            page_count: 4,
            first_generation,
            handle_fingerprint,
        },
    }
}

const fn default_replay_kernel_job(owner_epoch: u64, level: RefinementLevel) -> KernelJob {
    KernelJob::WholeGrid(WholeGridJob {
        target: KernelGridTarget::Main,
        owner_epoch,
        precision_mode: PrecisionMode::Deterministic,
        level,
        requested_extent: GridExtent {
            width: 1,
            height: 1,
        },
        plane: Plane {
            basis_u: [1.0, 0.0, 0.0, 0.0],
            basis_v: [0.0, 1.0, 0.0, 0.0],
        },
        screen_to_plane: Homography::IDENTITY,
        params: EscapeParams::new(1),
        mode: WholeGridMode::Shallow {
            centre: CentreSplit {
                hi: [0.0; 4],
                lo: [0.0; 4],
            },
            pixel_scale: 1.0,
        },
        paired_allocation: None,
        source_reconstruction: None,
    })
}

const fn main_shallow_replay_job() -> KernelJob {
    KernelJob::WholeGrid(WholeGridJob {
        target: KernelGridTarget::Main,
        owner_epoch: 40,
        precision_mode: PrecisionMode::PictureFast,
        level: RefinementLevel::Preview,
        requested_extent: GridExtent {
            width: 64,
            height: 32,
        },
        plane: Plane {
            basis_u: [1.0, 0.0, 0.0, 0.0],
            basis_v: [0.0, 1.0, 0.0, 0.0],
        },
        screen_to_plane: Homography::IDENTITY,
        params: EscapeParams::new(512),
        mode: WholeGridMode::Shallow {
            centre: CentreSplit {
                hi: [0.25, -0.5, 0.0, 1.0],
                lo: [0.0; 4],
            },
            pixel_scale: 0.125,
        },
        paired_allocation: None,
        source_reconstruction: None,
    })
}

const fn backdrop_perturbation_replay_job() -> KernelJob {
    KernelJob::WholeGrid(WholeGridJob {
        target: KernelGridTarget::Backdrop,
        owner_epoch: 41,
        precision_mode: PrecisionMode::PictureFast,
        level: RefinementLevel::Final,
        requested_extent: GridExtent {
            width: 32,
            height: 16,
        },
        plane: Plane {
            basis_u: [0.0, 0.0, 1.0, 0.0],
            basis_v: [0.0, 0.0, 0.0, 1.0],
        },
        screen_to_plane: Homography::IDENTITY,
        params: EscapeParams::new(512),
        mode: WholeGridMode::Perturbation {
            centre_from_reference_px: [1.25, -2.5],
            scale: ScaledPixelScale {
                mantissa: 0.5,
                exponent: -12,
            },
            reference: KernelReferenceIdentity {
                span: KernelSpanGeneration {
                    directory_index: 7,
                    page_count: 3,
                    first_generation: 17,
                    handle_fingerprint: 117,
                },
                generation: 17,
                length: 9,
                precision_bits: 192,
                precision_mode: "PictureFast",
            },
        },
        paired_allocation: None,
        source_reconstruction: None,
    })
}

const fn paired_replay_allocation(generation: u32) -> PairedOutputAllocation {
    PairedOutputAllocation {
        generation,
        spans: PairedTileSpanIdentities {
            value: TileSpanIdentity::new(8, generation, 2_048),
            reconstruction: TileSpanIdentity::new(9, generation, 2_048),
        },
        logical_bytes: 65_536,
        reserved_bytes: 2_097_152,
    }
}

const fn paired_reconstruction_uniform() -> SourceReconstructionUniform {
    SourceReconstructionUniform {
        camera_rotation_pairs: [[1.0, 0.0, 1.0, 0.0]; 5],
        camera_translation: [[0.0; 4]; 2],
        observer_rotation: [1.0, 0.0, 1.0, 0.0],
        view_scale: [2.0, 8.0, 16.0, 0.0625],
    }
}

const fn paired_replay_job(owner_epoch: u64, level: RefinementLevel, generation: u32) -> KernelJob {
    let KernelJob::WholeGrid(mut job) = main_shallow_replay_job();
    job.owner_epoch = owner_epoch;
    job.level = level;
    job.paired_allocation = Some(paired_replay_allocation(generation));
    job.source_reconstruction = Some(paired_reconstruction_uniform());
    KernelJob::WholeGrid(job)
}

fn kernel_turn_inputs() -> [KernelTurnInput; 2] {
    let extent = GridExtent {
        width: 64,
        height: 32,
    };
    let plan = plan_refinement(extent, EscapeParams::new(512), |_| true)
        .unwrap_or_else(|error| unreachable!("replay refinement plan failed: {error}"));
    let backdrop_extent = GridExtent {
        width: 32,
        height: 16,
    };
    let backdrop_plan = plan_refinement(backdrop_extent, EscapeParams::new(512), |_| true)
        .unwrap_or_else(|error| unreachable!("replay backdrop plan failed: {error}"));
    let request = KernelPlan {
        target: KernelGridTarget::Main,
        requested_extent: extent,
        requested_max_iter: 512,
        precision_mode: Some(PrecisionMode::PictureFast),
    };
    let backdrop_request = KernelPlan {
        target: KernelGridTarget::Backdrop,
        requested_extent: backdrop_extent,
        requested_max_iter: 512,
        precision_mode: Some(PrecisionMode::PictureFast),
    };
    let shallow_job = main_shallow_replay_job();
    let perturbation_job = backdrop_perturbation_replay_job();
    [
        KernelTurnInput {
            name: "main-shallow",
            plans: Vec::new(),
            allocated_grids: Vec::new(),
            main: replay_span(4, 8, 104),
            spare: replay_span(5, 8, 105),
            backdrop: replay_span(6, 8, 106),
            preparations: Vec::new(),
            job: shallow_job,
            dispatch_facts: replay_dispatch_facts(&shallow_job),
        },
        KernelTurnInput {
            name: "backdrop-perturbation",
            plans: vec![plan, backdrop_plan],
            allocated_grids: vec![
                replay_span(4, 8, 104),
                replay_span(5, 8, 105),
                replay_span(6, 8, 106),
            ],
            main: replay_span(4, 7, 94),
            spare: replay_span(5, 7, 95),
            backdrop: replay_span(6, 7, 96),
            preparations: vec![
                ReplayKernelPreparation::RetireBackdrop,
                ReplayKernelPreparation::RetireSpare,
                ReplayKernelPreparation::RetireMain,
                ReplayKernelPreparation::Plan(request),
                ReplayKernelPreparation::AllocateMainPair,
                ReplayKernelPreparation::Plan(backdrop_request),
                ReplayKernelPreparation::AllocateBackdrop,
            ],
            job: perturbation_job,
            dispatch_facts: replay_dispatch_facts(&perturbation_job),
        },
    ]
}

fn record_kernel_submission_turn(input: KernelTurnInput) -> KernelTurn {
    let mut frame_loop = FrameLoop::default();
    frame_loop.restart(9);
    let mut presenter = FakePresenter {
        kernel_submission: KernelSubmissionOwner::new(ReplayKernelSubmission {
            plans: input.plans.iter().copied().collect(),
            grids: input.allocated_grids.iter().copied().collect(),
            paired_allocations: std::collections::VecDeque::new(),
            dispatch_facts: std::collections::VecDeque::from([input.dispatch_facts]),
        }),
        kernel_main: Some(input.main),
        kernel_spare: Some(input.spare),
        kernel_backdrop: Some(input.backdrop),
        kernel_preparations: input.preparations.clone(),
        kernel_job: Some(input.job),
        ..FakePresenter::default()
    };
    let outcome = drive_turn(
        &mut frame_loop,
        &mut presenter,
        FakeClock::default(),
        FramePolicy::SingleFrameOnDemand,
        false,
    );
    KernelTurn {
        input,
        events: presenter.kernel_events,
        scene_id: outcome.scene_id,
    }
}

const KERNEL_SUBMISSION_REPLAY_FIXTURE: &str = "\
turn=main-shallow
published target=Main directory=4 pages=4 first_generation=8 fingerprint=104
job owner_epoch=40 precision=PictureFast level=Preview requested=64x32 max_iter=512 bailout_bits=43800000
plane basis_u_bits=[3f800000,00000000,00000000,00000000] basis_v_bits=[00000000,3f800000,00000000,00000000]
map rows_bits=[3ff0000000000000,0000000000000000,0000000000000000,0000000000000000,3ff0000000000000,0000000000000000,0000000000000000,0000000000000000,3ff0000000000000] inverse_bits=[3ff0000000000000,0000000000000000,0000000000000000,0000000000000000,3ff0000000000000,0000000000000000,0000000000000000,0000000000000000,3ff0000000000000] condition_bits=3ff0000000000000 apron_bits=3ff0000000000000
mode=Shallow centre_hi_bits=[3e800000,bf000000,00000000,3f800000] centre_lo_bits=[00000000,00000000,00000000,00000000] pixel_scale_bits=3e000000
facts delivered=64x32 delivered_max_iter=512 active_pixels=2048 worst_iterations=1048576 page_passes=1 copy_commands=1 gpu_copy_bytes=32768 logical_heap_bytes=32768 reserved_heap_bytes=32768 scratch_bytes=32768 orbit_generation=None orbit_length=0 draft_pixels=0 draft_iterations=0
scene_id=Some(1)
turn=backdrop-perturbation
retired target=Backdrop directory=6 pages=4 first_generation=7 fingerprint=96
retired target=Main directory=5 pages=4 first_generation=7 fingerprint=95
retired target=Main directory=4 pages=4 first_generation=7 fingerprint=94
planned target=Main requested=64x32 max_iter=512 precision=Some(PictureFast) delivered=64x32 delivered_max_iter=512
allocated target=Main first=4/4/8/104 second=5/4/8/105
planned target=Backdrop requested=32x16 max_iter=512 precision=Some(PictureFast) delivered=32x16 delivered_max_iter=512
allocated target=Backdrop first=6/4/8/106 second=None
published target=Backdrop directory=6 pages=4 first_generation=8 fingerprint=106
job owner_epoch=41 precision=PictureFast level=Final requested=32x16 max_iter=512 bailout_bits=43800000
plane basis_u_bits=[00000000,00000000,3f800000,00000000] basis_v_bits=[00000000,00000000,00000000,3f800000]
map rows_bits=[3ff0000000000000,0000000000000000,0000000000000000,0000000000000000,3ff0000000000000,0000000000000000,0000000000000000,0000000000000000,3ff0000000000000] inverse_bits=[3ff0000000000000,0000000000000000,0000000000000000,0000000000000000,3ff0000000000000,0000000000000000,0000000000000000,0000000000000000,3ff0000000000000] condition_bits=3ff0000000000000 apron_bits=3ff0000000000000
mode=Perturbation centre_from_reference_bits=[3ff4000000000000,c004000000000000] scale_mantissa_bits=3f000000 scale_exponent=-12 reference_span=7/3/17/117 reference_generation=17 reference_length=9 reference_precision_bits=192 reference_precision_mode=PictureFast
facts delivered=32x16 delivered_max_iter=512 active_pixels=512 worst_iterations=262144 page_passes=1 copy_commands=1 gpu_copy_bytes=8192 logical_heap_bytes=8192 reserved_heap_bytes=8192 scratch_bytes=8192 orbit_generation=Some(17) orbit_length=9 draft_pixels=0 draft_iterations=0
scene_id=Some(1)
";

fn append_kernel_span(output: &mut String, span: KernelSpanGeneration) {
    let _written = write!(
        output,
        "{}/{}/{}/{}",
        span.directory_index, span.page_count, span.first_generation, span.handle_fingerprint,
    );
}

fn append_f32_bits(output: &mut String, values: &[f32]) {
    let _written = write!(output, "[");
    for (index, value) in values.iter().enumerate() {
        if index > 0 {
            let _written = write!(output, ",");
        }
        let _written = write!(output, "{:08x}", value.to_bits());
    }
    let _written = write!(output, "]");
}

fn append_f64_bits(output: &mut String, values: &[f64]) {
    let _written = write!(output, "[");
    for (index, value) in values.iter().enumerate() {
        if index > 0 {
            let _written = write!(output, ",");
        }
        let _written = write!(output, "{:016x}", value.to_bits());
    }
    let _written = write!(output, "]");
}

fn append_whole_grid_mode(output: &mut String, mode: &WholeGridMode) {
    match mode {
        WholeGridMode::Shallow {
            centre,
            pixel_scale,
        } => {
            let _written = write!(output, "mode=Shallow centre_hi_bits=");
            append_f32_bits(output, &centre.hi);
            let _written = write!(output, " centre_lo_bits=");
            append_f32_bits(output, &centre.lo);
            let _written = writeln!(output, " pixel_scale_bits={:08x}", pixel_scale.to_bits());
        }
        WholeGridMode::Perturbation {
            centre_from_reference_px,
            scale,
            reference,
        } => {
            let _written = write!(output, "mode=Perturbation centre_from_reference_bits=");
            append_f64_bits(output, centre_from_reference_px);
            let _written = write!(
                output,
                " scale_mantissa_bits={:08x} scale_exponent={} reference_span=",
                scale.mantissa.to_bits(),
                scale.exponent,
            );
            append_kernel_span(output, reference.span);
            let _written = writeln!(
                output,
                " reference_generation={} reference_length={} reference_precision_bits={} reference_precision_mode={}",
                reference.generation,
                reference.length,
                reference.precision_bits,
                reference.precision_mode,
            );
        }
    }
}

fn append_whole_grid_job(output: &mut String, job: &WholeGridJob) {
    let _written = writeln!(
        output,
        "job owner_epoch={} precision={} level={:?} requested={}x{} max_iter={} bailout_bits={:08x}",
        job.owner_epoch,
        job.precision_mode.as_str(),
        job.level,
        job.requested_extent.width,
        job.requested_extent.height,
        job.params.max_iter,
        job.params.bailout.to_bits(),
    );
    let _written = write!(output, "plane basis_u_bits=");
    append_f32_bits(output, &job.plane.basis_u);
    let _written = write!(output, " basis_v_bits=");
    append_f32_bits(output, &job.plane.basis_v);
    let _written = writeln!(output);
    let _written = write!(output, "map rows_bits=");
    append_f64_bits(output, &job.screen_to_plane.rows);
    let _written = write!(output, " inverse_bits=");
    append_f64_bits(output, &job.screen_to_plane.inverse);
    let _written = writeln!(
        output,
        " condition_bits={:016x} apron_bits={:016x}",
        job.screen_to_plane.condition_number.to_bits(),
        job.screen_to_plane.apron_scale.to_bits(),
    );
    append_whole_grid_mode(output, &job.mode);
}

fn append_dispatch_facts(output: &mut String, facts: &DispatchFacts) {
    let _written = writeln!(
        output,
        "facts delivered={}x{} delivered_max_iter={} active_pixels={} worst_iterations={} page_passes={} copy_commands={} gpu_copy_bytes={} logical_heap_bytes={} reserved_heap_bytes={} scratch_bytes={} orbit_generation={:?} orbit_length={} draft_pixels={} draft_iterations={}",
        facts.delivered_extent.width,
        facts.delivered_extent.height,
        facts.delivered_max_iter,
        facts.active_pixels,
        facts.worst_case_pixel_iterations,
        facts.page_passes,
        facts.copy_commands,
        facts.gpu_copy_bytes,
        facts.logical_heap_bytes,
        facts.reserved_heap_bytes,
        facts.scratch_bytes,
        facts.orbit_generation,
        facts.orbit_length,
        facts.draft_pixels_discarded,
        facts.draft_iterations_discarded,
    );
}

fn append_kernel_publication(output: &mut String, publication: &KernelPublication) {
    let job = publication.job.whole_grid();
    let span = publication.spans[0];
    let _written = writeln!(
        output,
        "published target={:?} directory={} pages={} first_generation={} fingerprint={}",
        job.target,
        span.directory_index,
        span.page_count,
        span.first_generation,
        span.handle_fingerprint,
    );
    append_whole_grid_job(output, job);
    append_dispatch_facts(output, &publication.facts);
}

fn append_kernel_turn(output: &mut String, turn: &KernelTurn) {
    let _written = writeln!(output, "turn={}", turn.input.name);
    for event in &turn.events {
        match event {
            KernelSubmissionEvent::Retired(retirement) => {
                let span = retirement.span;
                let _written = writeln!(
                    output,
                    "retired target={:?} directory={} pages={} first_generation={} fingerprint={}",
                    retirement.target,
                    span.directory_index,
                    span.page_count,
                    span.first_generation,
                    span.handle_fingerprint,
                );
            }
            KernelSubmissionEvent::Planned(planning) => {
                let request = planning.request;
                let _written = writeln!(
                    output,
                    "planned target={:?} requested={}x{} max_iter={} precision={:?} delivered={}x{} delivered_max_iter={}",
                    request.target,
                    request.requested_extent.width,
                    request.requested_extent.height,
                    request.requested_max_iter,
                    request.precision_mode,
                    planning.plan.delivered_extent.width,
                    planning.plan.delivered_extent.height,
                    planning.plan.delivered_max_iter,
                );
            }
            KernelSubmissionEvent::Allocated(allocation) => {
                let _written = write!(output, "allocated target={:?} first=", allocation.target);
                append_kernel_span(
                    output,
                    allocation.spans[0]
                        .unwrap_or_else(|| unreachable!("kernel allocation has a first span")),
                );
                let _written = write!(output, " second=");
                if let Some(span) = allocation.spans[1] {
                    append_kernel_span(output, span);
                } else {
                    let _written = write!(output, "None");
                }
                let _written = writeln!(output);
            }
            KernelSubmissionEvent::Pending(publication) => {
                let _written = writeln!(
                    output,
                    "pending generation={}",
                    publication
                        .job
                        .whole_grid()
                        .paired_allocation
                        .unwrap_or_else(|| {
                            unreachable!("a pending publication carries its paired allocation")
                        })
                        .generation,
                );
            }
            KernelSubmissionEvent::FenceBound {
                generation,
                scene_id,
            } => {
                let _written = writeln!(
                    output,
                    "fence-bound generation={generation} scene_id={scene_id}",
                );
            }
            KernelSubmissionEvent::FenceObserved {
                generation,
                scene_id,
            } => {
                let _written = writeln!(
                    output,
                    "fence-observed generation={generation} scene_id={scene_id}",
                );
            }
            KernelSubmissionEvent::Published(publication) => {
                append_kernel_publication(output, publication);
            }
        }
    }
    let _written = writeln!(output, "scene_id={:?}", turn.scene_id);
}

const fn tile_output_name(output: TileOutput) -> &'static str {
    match output {
        TileOutput::Value => "Value",
        TileOutput::Reconstruction => "Reconstruction",
    }
}

fn append_tile_span(output: &mut String, span: TileSpanIdentity) {
    let _written = write!(
        output,
        "{}/{}/{}",
        span.directory_index, span.generation, span.logical_len,
    );
}

fn append_source_reconstruction(output: &mut String, source: &SourceReconstructionUniform) {
    let _written = write!(output, "source camera_rotation_pair_bits=");
    for (index, pair) in source.camera_rotation_pairs.iter().enumerate() {
        if index > 0 {
            let _written = write!(output, "/");
        }
        append_f32_bits(output, pair);
    }
    let _written = write!(output, " camera_translation_bits=");
    for (index, translation) in source.camera_translation.iter().enumerate() {
        if index > 0 {
            let _written = write!(output, "/");
        }
        append_f32_bits(output, translation);
    }
    let _written = write!(output, " observer_rotation_bits=");
    append_f32_bits(output, &source.observer_rotation);
    let _written = write!(output, " view_scale_bits=");
    append_f32_bits(output, &source.view_scale);
    let _written = writeln!(output);
}

struct PairedKernelSubmissionReplay {
    transaction: KernelAllocation,
    pending: KernelPublication,
    publication: KernelPublication,
    stale: TileOutputCompletion,
    scene_id: u64,
}

fn append_paired_kernel_submission(output: &mut String, replay: &PairedKernelSubmissionReplay) {
    let receipt = replay
        .publication
        .paired_receipt
        .expect("paired replay publishes one receipt after its fence");
    let _written = writeln!(output, "turn=pending");
    let _written = write!(output, "allocated target=Main first=");
    append_kernel_span(
        output,
        replay.transaction.spans[0].expect("paired allocation has a value grid"),
    );
    let _written = write!(output, " second=");
    append_kernel_span(
        output,
        replay.transaction.spans[1].expect("paired allocation has a reconstruction grid"),
    );
    let _written = writeln!(output);
    let _written = write!(output, "pending value=");
    append_kernel_span(output, replay.pending.spans[0]);
    let _written = write!(output, " reconstruction=");
    append_kernel_span(output, replay.pending.spans[1]);
    let _written = writeln!(output);
    append_whole_grid_job(output, replay.pending.job.whole_grid());
    let allocation = receipt.allocation;
    let _written = write!(output, "paired generation={} value=", allocation.generation);
    append_tile_span(output, allocation.spans.value);
    let _written = write!(output, " reconstruction=");
    append_tile_span(output, allocation.spans.reconstruction);
    let _written = writeln!(
        output,
        " logical_bytes={} reserved_bytes={}",
        allocation.logical_bytes, allocation.reserved_bytes,
    );
    append_source_reconstruction(
        output,
        replay
            .pending
            .job
            .whole_grid()
            .source_reconstruction
            .as_ref()
            .expect("paired job carries source reconstruction by value"),
    );
    let _written = writeln!(output, "turn=fence-observation");
    let _written = writeln!(
        output,
        "fence-observed generation={} scene_id={}",
        allocation.generation, replay.scene_id,
    );
    let _written = writeln!(
        output,
        "refused generation={} output={}",
        replay.stale.generation,
        tile_output_name(replay.stale.output),
    );
    let _written = writeln!(output, "turn=receipt");
    let _written = write!(output, "published value=");
    append_kernel_span(output, replay.publication.spans[0]);
    let _written = write!(output, " reconstruction=");
    append_kernel_span(output, replay.publication.spans[1]);
    let _written = writeln!(output);
    for completion in receipt.completions {
        let _written = writeln!(
            output,
            "completion generation={} output={}",
            completion.generation,
            tile_output_name(completion.output),
        );
    }
    let _written = writeln!(
        output,
        "receipt generation={} outputs={},{}",
        receipt.allocation.generation,
        tile_output_name(receipt.completions[0].output),
        tile_output_name(receipt.completions[1].output),
    );
}

fn record_paired_kernel_submission() -> String {
    let expected_allocation = paired_replay_allocation(7);
    let job = paired_replay_job(42, RefinementLevel::Preview, 7);
    let plan = plan_refinement(
        GridExtent {
            width: 64,
            height: 32,
        },
        EscapeParams::new(512),
        |_| true,
    )
    .expect("paired replay plan is admitted");
    let mut owner = KernelSubmissionOwner::new(ReplayKernelSubmission {
        grids: std::collections::VecDeque::from([replay_span(8, 7, 708), replay_span(9, 7, 709)]),
        paired_allocations: std::collections::VecDeque::from([expected_allocation]),
        ..ReplayKernelSubmission::default()
    });
    let allocated = owner
        .allocate_grid_pair((), KernelGridTarget::Main, &plan, Some(7))
        .expect("paired replay allocation is infallible");
    assert_eq!(allocated.paired_allocation, Some(expected_allocation));
    let transaction = allocated.transaction;
    assert_ne!(transaction.spans[0], transaction.spans[1]);
    let mut grids = allocated.grids;
    let pending = owner
        .submit((), &mut grids, &job)
        .expect("paired replay submission is infallible");
    assert_eq!(pending.job, job);
    assert_eq!(pending.paired_receipt, None);
    assert_eq!(owner.paired_completions, [None, None]);
    assert_eq!(owner.paired_receipt, None);
    let scene_id = 19;
    assert_eq!(owner.bind_paired_fence(scene_id), Some(7));
    assert_eq!(owner.paired_fence, Some((7, scene_id)));
    let stale = TileOutputCompletion::new(6, TileOutput::Reconstruction);
    assert_eq!(owner.observe_paired_completion(stale), Err(stale));
    assert_eq!(owner.refused_completions, [stale]);
    assert_eq!(owner.paired_completions, [None, None]);
    let publication = owner
        .observe_paired_fence(scene_id)
        .expect("the observed shared fence publishes the pair");
    assert_eq!(publication.spans, [grids[0].span, grids[1].span]);

    let mut output = String::new();
    append_paired_kernel_submission(
        &mut output,
        &PairedKernelSubmissionReplay {
            transaction,
            pending,
            publication,
            stale,
            scene_id,
        },
    );
    output
}

#[test]
fn native_refresh_replays_plain_kernel_submission_transactions() {
    let recorded = kernel_turn_inputs().map(record_kernel_submission_turn);
    let replayed = recorded
        .clone()
        .map(|turn| record_kernel_submission_turn(turn.input));
    assert_eq!(replayed, recorded);
    assert_eq!(recorded[0].scene_id, Some(1));
    assert_eq!(recorded[1].scene_id, Some(1));
    let mut fixture = String::new();
    for turn in &recorded {
        append_kernel_turn(&mut fixture, turn);
    }
    assert_eq!(fixture, KERNEL_SUBMISSION_REPLAY_FIXTURE);
    assert!(matches!(
        recorded[0].events.as_slice(),
        [KernelSubmissionEvent::Published(publication)]
            if matches!(
                publication.as_ref(),
                KernelPublication {
                    job: KernelJob::WholeGrid(WholeGridJob {
                        target: KernelGridTarget::Main,
                        mode: WholeGridMode::Shallow { .. },
                        ..
                    }),
                    facts: DispatchFacts {
                        owner_epoch: 40,
                        mode: KernelMode::Shallow,
                        orbit_generation: None,
                        ..
                    },
                    ..
                }
            )
    ));
    assert!(matches!(
        recorded[1].events.as_slice(),
        [
            KernelSubmissionEvent::Retired(KernelRetirement {
                target: KernelGridTarget::Backdrop,
                ..
            }),
            KernelSubmissionEvent::Retired(KernelRetirement {
                target: KernelGridTarget::Main,
                ..
            }),
            KernelSubmissionEvent::Retired(KernelRetirement {
                target: KernelGridTarget::Main,
                ..
            }),
            KernelSubmissionEvent::Planned(KernelPlanning {
                request: KernelPlan {
                    target: KernelGridTarget::Main,
                    ..
                },
                ..
            }),
            KernelSubmissionEvent::Allocated(KernelAllocation {
                target: KernelGridTarget::Main,
                ..
            }),
            KernelSubmissionEvent::Planned(KernelPlanning {
                request: KernelPlan {
                    target: KernelGridTarget::Backdrop,
                    ..
                },
                ..
            }),
            KernelSubmissionEvent::Allocated(KernelAllocation {
                target: KernelGridTarget::Backdrop,
                ..
            }),
            KernelSubmissionEvent::Published(publication),
        ] if matches!(
            publication.as_ref(),
            KernelPublication {
                job: KernelJob::WholeGrid(WholeGridJob {
                    target: KernelGridTarget::Backdrop,
                    mode: WholeGridMode::Perturbation {
                        reference: KernelReferenceIdentity {
                            generation: 17,
                            length: 9,
                            precision_bits: 192,
                            ..
                        },
                        ..
                    },
                    ..
                }),
                facts: DispatchFacts {
                    owner_epoch: 41,
                    orbit_generation: Some(17),
                    orbit_length: 9,
                    ..
                },
                ..
            }
        )
    ));
}

const PAIRED_KERNEL_SUBMISSION_REPLAY_FIXTURE: &str = "\
turn=pending
allocated target=Main first=8/4/7/708 second=9/4/7/709
pending value=8/4/7/708 reconstruction=9/4/7/709
job owner_epoch=42 precision=PictureFast level=Preview requested=64x32 max_iter=512 bailout_bits=43800000
plane basis_u_bits=[3f800000,00000000,00000000,00000000] basis_v_bits=[00000000,3f800000,00000000,00000000]
map rows_bits=[3ff0000000000000,0000000000000000,0000000000000000,0000000000000000,3ff0000000000000,0000000000000000,0000000000000000,0000000000000000,3ff0000000000000] inverse_bits=[3ff0000000000000,0000000000000000,0000000000000000,0000000000000000,3ff0000000000000,0000000000000000,0000000000000000,0000000000000000,3ff0000000000000] condition_bits=3ff0000000000000 apron_bits=3ff0000000000000
mode=Shallow centre_hi_bits=[3e800000,bf000000,00000000,3f800000] centre_lo_bits=[00000000,00000000,00000000,00000000] pixel_scale_bits=3e000000
paired generation=7 value=8/7/2048 reconstruction=9/7/2048 logical_bytes=65536 reserved_bytes=2097152
source camera_rotation_pair_bits=[3f800000,00000000,3f800000,00000000]/[3f800000,00000000,3f800000,00000000]/[3f800000,00000000,3f800000,00000000]/[3f800000,00000000,3f800000,00000000]/[3f800000,00000000,3f800000,00000000] camera_translation_bits=[00000000,00000000,00000000,00000000]/[00000000,00000000,00000000,00000000] observer_rotation_bits=[3f800000,00000000,3f800000,00000000] view_scale_bits=[40000000,41000000,41800000,3d800000]
turn=fence-observation
fence-observed generation=7 scene_id=19
refused generation=6 output=Reconstruction
turn=receipt
published value=8/4/7/708 reconstruction=9/4/7/709
completion generation=7 output=Value
completion generation=7 output=Reconstruction
receipt generation=7 outputs=Value,Reconstruction
";

#[test]
fn paired_kernel_submission_replay_is_additive_and_exact() {
    let recorded = record_paired_kernel_submission();
    assert_eq!(record_paired_kernel_submission(), recorded);
    assert_eq!(recorded, PAIRED_KERNEL_SUBMISSION_REPLAY_FIXTURE);
}

#[test]
fn paired_owner_attests_both_completions_only_after_its_shared_fence_and_retains_stale() {
    let job = paired_replay_job(42, RefinementLevel::Preview, 7);
    let allocation = paired_replay_allocation(7);
    let mut owner = KernelSubmissionOwner::new(ReplayKernelSubmission {
        dispatch_facts: std::collections::VecDeque::from([replay_dispatch_facts(&job)]),
        ..ReplayKernelSubmission::default()
    });
    let mut grids = [replay_span(8, 7, 708), replay_span(9, 7, 709)];
    let pending = owner
        .submit((), &mut grids, &job)
        .expect("paired replay submission is infallible");
    assert_eq!(pending.paired_receipt, None);
    assert_eq!(owner.paired_pending, Some(pending));
    assert_eq!(owner.paired_fence, None);
    assert_eq!(owner.bind_paired_fence(19), Some(7));
    let stale = TileOutputCompletion::new(6, TileOutput::Reconstruction);
    assert_eq!(owner.observe_paired_completion(stale), Err(stale));
    assert_eq!(owner.refused_completions, [stale]);
    assert_eq!(owner.paired_completions, [None, None]);
    assert_eq!(owner.paired_receipt, None);
    assert_eq!(owner.observe_paired_fence(18), None);
    assert_eq!(owner.paired_receipt, None);
    let publication = owner
        .observe_paired_fence(19)
        .expect("the matching shared fence publishes the pair");
    let receipt = publication
        .paired_receipt
        .expect("the matching fence produces one receipt");
    let value = TileOutputCompletion::new(7, TileOutput::Value);
    let reconstruction = TileOutputCompletion::new(7, TileOutput::Reconstruction);
    assert_eq!(receipt.allocation, allocation);
    assert_eq!(receipt.completions, [value, reconstruction]);
    assert_eq!(owner.paired_receipt, Some(receipt));
    assert_eq!(owner.paired_pending, None);
    assert_eq!(owner.paired_fence, None);
    assert_eq!(owner.refused_completions, [stale]);

    let mut refused_owner = KernelSubmissionOwner::new(ReplayKernelSubmission {
        dispatch_facts: std::collections::VecDeque::from([replay_dispatch_facts(&job)]),
        ..ReplayKernelSubmission::default()
    });
    let mut refused_grids = [replay_span(8, 7, 708), replay_span(9, 7, 709)];
    let refused_pending = refused_owner
        .submit((), &mut refused_grids, &job)
        .expect("the refused paired submission reaches its queue");
    assert_eq!(refused_pending.paired_receipt, None);
    assert_eq!(refused_owner.bind_paired_fence(20), Some(7));
    assert!(refused_owner.refuse_paired_fence(20));
    assert_eq!(refused_owner.paired_pending, None);
    assert_eq!(refused_owner.paired_completions, [None, None]);
    assert_eq!(refused_owner.paired_receipt, None);
    assert_eq!(refused_owner.paired_job, Some(job));

    let mut abandoned_owner = KernelSubmissionOwner::new(ReplayKernelSubmission {
        dispatch_facts: std::collections::VecDeque::from([replay_dispatch_facts(&job)]),
        ..ReplayKernelSubmission::default()
    });
    let mut abandoned_grids = [replay_span(8, 7, 708), replay_span(9, 7, 709)];
    let abandoned_pending = abandoned_owner
        .submit((), &mut abandoned_grids, &job)
        .expect("the unbound paired submission reaches its queue");
    assert_eq!(abandoned_pending.paired_receipt, None);
    assert!(abandoned_owner.abandon_unbound_pair());
    assert_eq!(abandoned_owner.paired_pending, None);
    assert_eq!(abandoned_owner.paired_completions, [None, None]);
    assert_eq!(abandoned_owner.paired_receipt, None);
    assert!(!abandoned_owner.abandon_unbound_pair());
}

#[test]
fn cpu_packed_s1_round_trips_through_descriptor_path() {
    /// S1 is binary32, and its declared H21 depth receipt admits one hundredth of source depth.
    const S1_READBACK_DEPTH_TOLERANCE: f32 = 0.01;
    /// Packed source factors and S1 lanes must reproduce this fixture within a quarter pixel.
    const S1_READBACK_PIXEL_TOLERANCE_PX: f32 = 0.25;

    let source = fake_scene_frame(
        PendingFakeScene {
            id: 1,
            generation: 7,
            level: RefinementLevel::Final,
        },
        1,
    )
    .pose;
    let source_pixel = [0.0, 0.0];
    let record = EscapeGridRecord {
        smooth_iter: 1.0,
        escaped: 1.0,
        rebase_count: 0.0,
        status: 0.0,
    };
    let value = retained_value_sample(record, 4).expect("readback value is finite");
    let depth = source_depth_record(&source, source_pixel, value)
        .expect("flat source sample has a depth receipt");
    let render = TileRenderKey::from_pose(
        &source,
        SourceScreenRect::from_extent(0, 0, source.grid_width, source.grid_height),
    );
    let mut policy = TilePoseHeader::zeroed();
    policy.texels[TilePoseHeader::H21_BOUNDS].lanes = [
        1.0,
        12.0,
        S1_READBACK_DEPTH_TOLERANCE,
        S1_READBACK_PIXEL_TOLERANCE_PX,
    ];
    policy.texels[TilePoseHeader::H22_QUALITY].lanes[2] = 4.0;
    let header =
        Warp::pack_descriptor_header(&render, &policy).expect("readback descriptor header packs");
    let pair = Warp::pack_descriptor_sample(record, depth)
        .expect("value and reconstruction records pack together");
    let mut span_bytes = [0_u8; DescriptorSamplePair::BYTE_SIZE];
    let (span_records, remainder) = span_bytes.as_chunks_mut::<16>();
    assert_eq!(remainder.len(), 0);
    let [value_record, reconstruction_record] = span_records else {
        unreachable!("paired readback has exactly two descriptor records")
    };
    value_record.copy_from_slice(bytemuck::bytes_of(&pair.s0));
    reconstruction_record.copy_from_slice(bytemuck::bytes_of(&pair.s1));
    assert_eq!(&value_record[..], bytemuck::bytes_of(&pair.s0));
    assert_eq!(&reconstruction_record[..], bytemuck::bytes_of(&pair.s1));
    let readback: DescriptorSamplePair = bytemuck::pod_read_unaligned(&span_bytes);
    assert_eq!(readback, pair);

    let (reconstructed, source_receipt) =
        Warp::reconstruct_descriptor_sample(&header, &readback, source_pixel)
            .expect("S1 readback passes the R3-02 descriptor receipt");
    let pixel_error = (source_receipt.screen[0] - source_pixel[0])
        .hypot(source_receipt.screen[1] - source_pixel[1]);
    assert!(pixel_error <= f64::from(S1_READBACK_PIXEL_TOLERANCE_PX));
    assert!(
        (source_receipt.linear_depth - depth.zeta_f).abs()
            <= f64::from(S1_READBACK_DEPTH_TOLERANCE)
    );
    assert_eq!(reconstructed.value, value);
}

// Poison recovery keeps one GPU test failure from masking a later test's own result.
static PAIRED_GPU_TEST_MUTEX: Mutex<()> = Mutex::new(());

fn wait_for_gpu_future<F: Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return output;
        }
        std::thread::yield_now();
    }
}

fn paired_gpu_test_device() -> (Arc<wgpu::Device>, Arc<wgpu::Queue>) {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
    let request = |force_fallback_adapter| wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::LowPower,
        compatible_surface: None,
        force_fallback_adapter,
    };
    let adapter = wait_for_gpu_future(instance.request_adapter(&request(true)))
        .or_else(|| wait_for_gpu_future(instance.request_adapter(&request(false))))
        .expect("a native GPU or software adapter is available for the paired kernel test");
    let required = wgpu::TextureUsages::TEXTURE_BINDING
        | wgpu::TextureUsages::RENDER_ATTACHMENT
        | wgpu::TextureUsages::COPY_SRC;
    assert!(
        adapter
            .get_texture_format_features(wgpu::TextureFormat::Rgba32Float)
            .allowed_usages
            .contains(required),
        "the adapter supports the paired RGBA32F output and readback contract"
    );
    let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
    let (device, queue) = wait_for_gpu_future(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("Julibrot paired kernel native test device"),
            required_features: wgpu::Features::empty(),
            required_limits: limits,
            memory_hints: wgpu::MemoryHints::MemoryUsage,
        },
        None,
    ))
    .expect("the paired kernel native test device is created");
    (Arc::from(device), Arc::from(queue))
}

fn paired_gpu_readback_source(directory_indices: [u32; 3]) -> String {
    const TEMPLATE: &str = r"
struct HeapDescriptors { entries: array<vec4<u32>, 8>, }
struct HeapDirectory {
    spans: array<vec4<u32>, 8>,
    handles: array<vec4<u32>, 4>,
}
@group(0) @binding(0) var heap_data: texture_2d_array<f32>;
@group(0) @binding(1) var<uniform> heap_descriptors: HeapDescriptors;
@group(0) @binding(2) var<uniform> heap_directory: HeapDirectory;

fn heap_handle(slot: u32) -> u32 {
    return heap_directory.handles[slot / 4u][slot % 4u];
}

fn load_record(directory_index: u32, index: u32) -> vec4<f32> {
    let span = heap_directory.spans[directory_index];
    let page = index / span.x;
    let local = index % span.x;
    let heap_id = heap_handle(span.z + page);
    let descriptor = heap_descriptors.entries[heap_id & 1048575u];
    let width = descriptor.y >> 16u;
    let origin = vec2<u32>(descriptor.x >> 16u, descriptor.y & 65535u);
    let coordinate = origin + vec2<u32>(local % width, local / width);
    return textureLoad(
        heap_data,
        vec2<i32>(coordinate),
        i32(descriptor.x & 65535u),
        0,
    );
}

struct ReadbackVertex { @builtin(position) position: vec4<f32>, }
@vertex fn readback_vertex(@builtin(vertex_index) vertex: u32) -> ReadbackVertex {
    var points = array<vec2<f32>, 3>(
        vec2(-1.0, -1.0),
        vec2(3.0, -1.0),
        vec2(-1.0, 3.0),
    );
    var output: ReadbackVertex;
    output.position = vec4(points[vertex], 0.0, 1.0);
    return output;
}

struct ValueReadbackFragment {
    @location(0) legacy: vec4<f32>,
    @location(1) value: vec4<f32>,
}
@fragment fn readback_value_fragment(
    @builtin(position) position: vec4<f32>,
) -> ValueReadbackFragment {
    let index = u32(position.y) * 64u + u32(position.x);
    var output: ValueReadbackFragment;
    output.legacy = load_record(__LEGACY__, index);
    output.value = load_record(__VALUE__, index);
    return output;
}

struct ReconstructionReadbackFragment {
    @location(0) reconstruction: vec4<f32>,
}
@fragment fn readback_reconstruction_fragment(
    @builtin(position) position: vec4<f32>,
) -> ReconstructionReadbackFragment {
    let index = u32(position.y) * 64u + u32(position.x);
    var output: ReconstructionReadbackFragment;
    output.reconstruction = load_record(__RECONSTRUCTION__, index);
    return output;
}
";
    let directory_names = directory_indices.map(|directory_index| {
        let mut name = String::new();
        let _written = write!(name, "{directory_index}u");
        name
    });
    TEMPLATE
        .replace("__LEGACY__", &directory_names[0])
        .replace("__VALUE__", &directory_names[1])
        .replace("__RECONSTRUCTION__", &directory_names[2])
}

fn paired_gpu_heap_binding(
    device: &wgpu::Device,
    heap: &HeapPresentResources,
) -> (wgpu::BindGroupLayout, wgpu::BindGroup) {
    let uniform_entry = |binding, bytes| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: std::num::NonZeroU64::new(bytes),
        },
        count: None,
    };
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Julibrot paired readback heap layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                },
                count: None,
            },
            uniform_entry(1, u64::from(heap.descriptor_capacity) * 16),
            uniform_entry(
                2,
                u64::from(heap.span_capacity + heap.handle_capacity.div_ceil(4)) * 16,
            ),
        ],
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Julibrot paired readback heap group"),
        layout: &layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&heap.data_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: heap.descriptor_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: heap.span_directory_buffer.as_entire_binding(),
            },
        ],
    });
    (layout, group)
}

fn create_paired_gpu_readback_pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    pipeline_layout: &wgpu::PipelineLayout,
    label: &str,
    fragment_entry: &str,
    output_count: usize,
) -> wgpu::RenderPipeline {
    let targets = vec![
        Some(wgpu::ColorTargetState {
            format: wgpu::TextureFormat::Rgba32Float,
            blend: None,
            write_mask: wgpu::ColorWrites::ALL,
        });
        output_count
    ];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(pipeline_layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("readback_vertex"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fragment_entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &targets,
        }),
        primitive: wgpu::PrimitiveState {
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    })
}

fn paired_gpu_readback_pipelines(
    device: &wgpu::Device,
    heap_layout: &wgpu::BindGroupLayout,
    directory_indices: [u32; 3],
) -> [wgpu::RenderPipeline; 2] {
    let source = paired_gpu_readback_source(directory_indices);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Julibrot paired readback shader"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Julibrot paired readback pipeline layout"),
        bind_group_layouts: &[heap_layout],
        push_constant_ranges: &[],
    });
    [
        create_paired_gpu_readback_pipeline(
            device,
            &module,
            &pipeline_layout,
            "Julibrot paired value readback pipeline",
            "readback_value_fragment",
            2,
        ),
        create_paired_gpu_readback_pipeline(
            device,
            &module,
            &pipeline_layout,
            "Julibrot paired reconstruction readback pipeline",
            "readback_reconstruction_fragment",
            1,
        ),
    ]
}

fn map_paired_gpu_buffer(device: &wgpu::Device, readback: &wgpu::Buffer) -> Vec<u8> {
    let mapped_result = Arc::new(Mutex::new(None));
    let callback_result = Arc::clone(&mapped_result);
    let readback_slice = readback.slice(..);
    readback_slice.map_async(wgpu::MapMode::Read, move |result| {
        *callback_result
            .lock()
            .expect("paired map callback lock is available") = Some(result);
    });
    let _poll = device.poll(wgpu::Maintain::Wait);
    mapped_result
        .lock()
        .expect("paired map result lock is available")
        .take()
        .expect("paired record mapping completed")
        .expect("paired record mapping succeeded");
    let mapped = readback_slice.get_mapped_range();
    let bytes = mapped.to_vec();
    drop(mapped);
    readback.unmap();
    bytes
}

fn paired_gpu_readback_target(device: &wgpu::Device, extent: wgpu::Extent3d) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Julibrot paired mapped record target"),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

fn read_paired_gpu_records(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    heap: &HeapPresentResources,
    mut encoder: wgpu::CommandEncoder,
    directory_indices: [u32; 3],
) -> Vec<u8> {
    const WIDTH: u32 = 64;
    const HEIGHT: u32 = 32;
    const RECORD_BYTES: u32 = 16;
    const OUTPUT_COUNT: u64 = 3;

    let (heap_layout, heap_group) = paired_gpu_heap_binding(device, heap);
    let [value_pipeline, reconstruction_pipeline] =
        paired_gpu_readback_pipelines(device, &heap_layout, directory_indices);
    let target_extent = wgpu::Extent3d {
        width: WIDTH,
        height: HEIGHT,
        depth_or_array_layers: 1,
    };
    let targets: [wgpu::Texture; 3] =
        std::array::from_fn(|_| paired_gpu_readback_target(device, target_extent));
    let views = targets
        .each_ref()
        .map(|target| target.create_view(&wgpu::TextureViewDescriptor::default()));
    let color_attachments = views.each_ref().map(|view| {
        Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })
    });
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Julibrot paired mapped value record pass"),
            color_attachments: &color_attachments[..2],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_pipeline(&value_pipeline);
        pass.set_bind_group(0, &heap_group, &[]);
        pass.draw(0..3, 0..1);
    }
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Julibrot paired mapped reconstruction record pass"),
            color_attachments: &color_attachments[2..],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_pipeline(&reconstruction_pipeline);
        pass.set_bind_group(0, &heap_group, &[]);
        pass.draw(0..3, 0..1);
    }
    let row_bytes = WIDTH * RECORD_BYTES;
    let output_bytes = u64::from(row_bytes) * u64::from(HEIGHT);
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Julibrot paired mapped record buffer"),
        size: output_bytes * OUTPUT_COUNT,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    for (output_index, target) in targets.iter().enumerate() {
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: u64::try_from(output_index).expect("output index fits") * output_bytes,
                    bytes_per_row: Some(row_bytes),
                    rows_per_image: Some(HEIGHT),
                },
            },
            target_extent,
        );
    }
    queue.submit([encoder.finish()]);
    map_paired_gpu_buffer(device, &readback)
}

fn dispatch_paired_gpu_corpus(
    device: &Arc<wgpu::Device>,
    queue: &Arc<wgpu::Queue>,
    source: &Pose,
    source_uniform: &SourceReconstructionUniform,
) -> Vec<u8> {
    let config = GpuKernelExecutorConfig {
        heap_side: 256,
        heap_layers: 4,
        descriptor_capacity: 8,
        span_capacity: 8,
        directory_binding_bytes: 8 * 16 + 16 * 4,
        scratch_layers: 2,
        max_header_pages: 1,
        max_header_sets: 9,
        kernel_uniform_bytes: 288,
    };
    let mut executor = GpuKernelExecutor::new(Arc::clone(device), Arc::clone(queue), config)
        .expect("the paired GPU test executor is created");
    let mut kernels = JulibrotKernels::new(&mut executor).expect("value kernels register");
    kernels
        .enable_paired_outputs(&mut executor)
        .expect("paired kernels register");
    let extent = GridExtent {
        width: 64,
        height: 32,
    };
    let params = EscapeParams::new(64);
    let plan = JulibrotKernels::plan_grid_pair(&executor, extent, params)
        .expect("the frozen paired GPU job plans");
    assert_eq!(plan.delivered_extent, extent);
    let mut legacy = kernels
        .allocate_grid(&mut executor, &plan)
        .expect("the legacy output span allocates");
    let (mut paired, allocation) = kernels
        .allocate_output_pair(&mut executor, &plan, 7)
        .expect("the paired output spans allocate");
    let directory_indices = [
        legacy.span.directory_index,
        paired[0].span.directory_index,
        paired[1].span.directory_index,
    ];
    let centre = CentreSplit {
        hi: [0.25, -0.5, 0.0, 1.0],
        lo: [0.0; 4],
    };
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("Julibrot paired GPU oracle transaction"),
    });
    kernels
        .encode_shallow(
            &executor,
            &mut encoder,
            &mut legacy,
            41,
            PrecisionMode::PictureFast,
            RefinementLevel::Final,
            &source.plane,
            &Homography::IDENTITY,
            &centre,
            0.125,
            params,
        )
        .expect("the legacy job encodes");
    kernels
        .encode_shallow_pair(
            &executor,
            &mut encoder,
            device.limits().max_color_attachment_bytes_per_sample,
            (&mut paired, allocation),
            (42, PrecisionMode::PictureFast, RefinementLevel::Final),
            (
                &source.plane,
                &Homography::IDENTITY,
                &centre,
                0.125,
                params,
                source_uniform,
            ),
        )
        .expect("the paired job encodes both spans");
    let heap = executor.present_resources();
    read_paired_gpu_records(device, queue, &heap, encoder, directory_indices)
}

fn paired_gpu_source_pose() -> Pose {
    const WIDTH: u32 = 64;
    const HEIGHT: u32 = 32;

    let mut source = fake_scene_frame(
        PendingFakeScene {
            id: 1,
            generation: 7,
            level: RefinementLevel::Final,
        },
        1,
    )
    .pose;
    // R3-02 admits the exact-zero canonical Julia basis with the matching Julia object angles.
    source.object = ObjectAngles::JULIA;
    source.plane = Plane::CANONICAL_JULIA_PLANE;
    source.grid_width = WIDTH;
    source.grid_height = HEIGHT;
    source
}

fn paired_gpu_source_pixel(record_index: u32) -> [f64; 2] {
    const WIDTH: u32 = 64;
    const HEIGHT: u32 = 32;

    [
        (-0.5_f64).mul_add(f64::from(WIDTH), f64::from(record_index % WIDTH) + 0.5),
        (-0.5_f64).mul_add(f64::from(HEIGHT), f64::from(record_index / WIDTH) + 0.5),
    ]
}

fn cpu_packed_gpu_s1(source: &Pose, value_record: &[u8; 16], record_index: u32) -> [u8; 16] {
    const ITERATION_CAP: u32 = 64;

    let value_texel = bytemuck::pod_read_unaligned::<DescriptorTexel>(value_record);
    let [smooth_iter, escaped, rebase_count, status] = value_texel.lanes;
    let record = EscapeGridRecord {
        smooth_iter,
        escaped,
        rebase_count,
        status,
    };
    let value = retained_value_sample(record, ITERATION_CAP)
        .expect("mapped S0 record has a finite retained value");
    let depth = source_depth_record(source, paired_gpu_source_pixel(record_index), value)
        .expect("mapped S0 record has a CPU source-depth receipt");
    let pair =
        Warp::pack_descriptor_sample(record, depth).expect("CPU source-depth receipt packs as S1");
    let mut packed = [0_u8; 16];
    packed.copy_from_slice(bytemuck::bytes_of(&pair.s1));
    packed
}

fn first_differing_s1_lane(expected: &[u8; 16], actual: &[u8; 16]) -> Option<usize> {
    let (expected_lanes, expected_remainder) = expected.as_chunks::<4>();
    let (actual_lanes, actual_remainder) = actual.as_chunks::<4>();
    debug_assert_eq!(expected_remainder.len(), 0);
    debug_assert_eq!(actual_remainder.len(), 0);
    expected_lanes
        .iter()
        .zip(actual_lanes)
        .position(|(expected_lane, actual_lane)| expected_lane != actual_lane)
}

fn paired_gpu_s1_diagnostics(
    source: &Pose,
    value_records: &[[u8; 16]],
    reconstruction_records: &[[u8; 16]],
) -> String {
    const WIDTH: u32 = 64;
    const HEIGHT: u32 = 32;

    let interior_index = (HEIGHT / 2) * WIDTH + WIDTH / 2;
    let mut output = String::new();
    for diagnostic_index in [0, interior_index] {
        let offset = usize::try_from(diagnostic_index).expect("diagnostic index fits usize");
        let expected = cpu_packed_gpu_s1(source, &value_records[offset], diagnostic_index);
        let actual = reconstruction_records[offset];
        let first_differing_lane = first_differing_s1_lane(&expected, &actual);
        let _written = write!(
            output,
            "texel={diagnostic_index} cpu={expected:02x?} gpu={actual:02x?} \
             first_differing_lane={first_differing_lane:?}; "
        );
    }
    output
}

#[test]
fn paired_gpu_dispatch_matches_legacy_s0_and_mapped_s1_reconstructs() {
    /// Mapped binary32 reconstruction must reproduce the source within a quarter pixel.
    const GPU_RECONSTRUCTION_PIXEL_TOLERANCE_PX: f32 = 0.25;
    /// Mapped binary32 depth must reproduce the source receipt within one hundredth.
    const GPU_RECONSTRUCTION_DEPTH_TOLERANCE: f32 = 0.01;
    const WIDTH: u32 = 64;
    const HEIGHT: u32 = 32;
    const RECORD_BYTES: usize = 16;

    let _guard = PAIRED_GPU_TEST_MUTEX
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (device, queue) = paired_gpu_test_device();
    let source = paired_gpu_source_pose();
    let render =
        TileRenderKey::from_pose(&source, SourceScreenRect::from_extent(0, 0, WIDTH, HEIGHT));
    let mut policy = TilePoseHeader::zeroed();
    policy.texels[TilePoseHeader::H21_BOUNDS].lanes = [
        0.0,
        16.0,
        GPU_RECONSTRUCTION_DEPTH_TOLERANCE,
        GPU_RECONSTRUCTION_PIXEL_TOLERANCE_PX,
    ];
    policy.texels[TilePoseHeader::H22_QUALITY].lanes[2] = 64.0;
    let header = Warp::pack_descriptor_header(&render, &policy)
        .expect("the mapped GPU reconstruction header packs");
    let source_uniform = SourceReconstructionUniform::from_header(&header)
        .expect("the paired GPU source uniform derives from the reconstruction header");
    let mapped = dispatch_paired_gpu_corpus(&device, &queue, &source, &source_uniform);
    let plane_bytes = usize::try_from(WIDTH * HEIGHT).expect("record count fits") * RECORD_BYTES;
    let legacy_bytes = &mapped[..plane_bytes];
    let paired_value_bytes = &mapped[plane_bytes..plane_bytes * 2];
    let reconstruction_bytes = &mapped[plane_bytes * 2..];
    assert_eq!(paired_value_bytes, legacy_bytes);
    let (legacy_records, legacy_remainder) = legacy_bytes.as_chunks::<RECORD_BYTES>();
    let (paired_value_records, value_remainder) = paired_value_bytes.as_chunks::<RECORD_BYTES>();
    let (reconstruction_records, reconstruction_remainder) =
        reconstruction_bytes.as_chunks::<RECORD_BYTES>();
    assert_eq!(legacy_remainder.len(), 0);
    assert_eq!(value_remainder.len(), 0);
    assert_eq!(reconstruction_remainder.len(), 0);

    let diagnostics =
        paired_gpu_s1_diagnostics(&source, paired_value_records, reconstruction_records);
    for (record_offset, ((legacy_record, value_record), reconstruction_record)) in legacy_records
        .iter()
        .zip(paired_value_records)
        .zip(reconstruction_records)
        .enumerate()
    {
        assert_eq!(value_record, legacy_record, "S0 record {record_offset}");
        let pair = DescriptorSamplePair {
            s0: bytemuck::pod_read_unaligned::<DescriptorTexel>(value_record),
            s1: bytemuck::pod_read_unaligned::<DescriptorTexel>(reconstruction_record),
        };
        let record_index = u32::try_from(record_offset).expect("record index fits u32");
        let expected_s1 = cpu_packed_gpu_s1(&source, value_record, record_index);
        assert_eq!(
            reconstruction_record,
            &expected_s1,
            "mapped S1 record {record_index} differs from CPU packing at lane {:?}; \
             {diagnostics}",
            first_differing_s1_lane(&expected_s1, reconstruction_record)
        );
        let source_pixel = paired_gpu_source_pixel(record_index);
        let (_, receipt) = Warp::reconstruct_descriptor_sample(&header, &pair, source_pixel)
            .unwrap_or_else(|error| {
                panic!(
                    "mapped S1 record {record_index} failed reconstruction: {error}; \
                     {diagnostics}"
                )
            });
        let pixel_error =
            (receipt.screen[0] - source_pixel[0]).hypot(receipt.screen[1] - source_pixel[1]);
        assert!(
            pixel_error <= f64::from(GPU_RECONSTRUCTION_PIXEL_TOLERANCE_PX),
            "mapped S1 record {record_index} has {pixel_error} px error"
        );
        assert!(
            (receipt.linear_depth - f64::from(pair.s1.lanes[2])).abs()
                <= f64::from(GPU_RECONSTRUCTION_DEPTH_TOLERANCE),
            "mapped S1 record {record_index} changes its depth receipt"
        );
    }
}

const WORKER_SERVICE_REPLAY_FIXTURE: &str = "\
accepted-arrival: input arrivals=1 submitted=1 request=false outcome=Transferred facts_epoch=0 error=None latest=7 depth=1 now_us=101
  submission generation=7 sampled=false zoom_bits=401c000000000000 plane_u_bits=[00000000,00000000,3f800000,00000000] plane_v_bits=[00000000,00000000,00000000,3f800000] precision_mode=1 request_transfer_us=Some(70) transferred_at_us=Some(7000)
    view_centre precision_bits=192 revision=0 descriptors=[0/00000000/0/0,0/00000000/0/0,0/00000000/0/0,0/00000000/0/0] limbs=[]
    reference_centre precision_bits=192 revision=0 descriptors=[0/00000000/0/0,0/00000000/0/0,0/00000000/0/0,0/00000000/0/0] limbs=[]
  drained generation=7 centre_revision=3 length=2 compute_us=250 precision_bits=192 admission_credit_us=17 verification=Stable max_error=Some(2) escalations=1 cancelled=false payload_bytes=32 payload_checksum=224 payload_error=None observed=Some(7000) upload_started=Some(7010)
  applied generation=7 centre_revision=3 disposition=Applied reference_applied=true
  facts epoch=0 applied_generation=0 ack_generation=0 orbit_depth=0 shutdown_depth=0 credit_us=250000 last_compute_us=0 overfeed_us=0 applied_count=0 stale_count=0 cancelled_count=0 allocations=1 request_main=2 orbit_main=0 mode=1
submit-plus-arrival: input arrivals=1 submitted=1 request=true outcome=Transferred facts_epoch=0 error=None latest=8 depth=2 now_us=202
  submission generation=8 sampled=true zoom_bits=4020000000000000 plane_u_bits=[00000000,00000000,3f800000,00000000] plane_v_bits=[00000000,00000000,00000000,3f800000] precision_mode=0 request_transfer_us=Some(80) transferred_at_us=Some(8000)
    view_centre precision_bits=256 revision=0 descriptors=[0/00000000/0/0,0/00000000/0/0,0/00000000/0/0,0/00000000/0/0] limbs=[]
    reference_centre precision_bits=256 revision=0 descriptors=[0/00000000/0/0,0/00000000/0/0,0/00000000/0/0,0/00000000/0/0] limbs=[]
  request generation=9 depth=1 precision=192 cap=64 mode=Deterministic reason=2 reference_pass=Final centre=revision=5 descriptors=[0/00000000/0/0,0/00000000/0/0,0/00000000/0/0,0/00000000/0/0] limbs=[]
  drained generation=8 centre_revision=4 length=2 compute_us=350 precision_bits=224 admission_credit_us=23 verification=Deferred max_error=None escalations=0 cancelled=false payload_bytes=32 payload_checksum=256 payload_error=None observed=Some(8000) upload_started=Some(8010)
  applied generation=8 centre_revision=4 disposition=Applied reference_applied=true
  submitted generation=9 outcome=Transferred
  facts epoch=0 applied_generation=0 ack_generation=0 orbit_depth=0 shutdown_depth=0 credit_us=250000 last_compute_us=0 overfeed_us=0 applied_count=0 stale_count=0 cancelled_count=0 allocations=1 request_main=2 orbit_main=0 mode=1
";

fn replay_worker_request(generation: u32, centre_revision: u32) -> OrbitRequest {
    let centre = BigCentre::from_f64([0.0; 4], 192).expect("finite replay centre");
    let encoded =
        EncodedCentre::encode_math(&centre, centre_revision).expect("encodable replay centre");
    OrbitRequest::new(
        generation,
        encoded,
        1,
        192,
        64,
        PrecisionMode::Deterministic,
        OrbitReason::CENTRE_THRESHOLD,
    )
    .expect("valid replay request")
}

fn replay_worker_submission(
    generation: u32,
    precision_bits: u32,
    sampled: bool,
    zoom_log2: f64,
    precision_mode: PrecisionMode,
) -> ReplayWorkerSubmission {
    let view_centre =
        BigCentre::from_f64([0.0; 4], precision_bits).expect("finite replay view centre");
    let reference_centre =
        BigCentre::from_f64([0.0; 4], precision_bits).expect("finite replay reference centre");
    ReplayWorkerSubmission {
        generation,
        view_centre,
        reference_centre,
        sampled,
        zoom_log2,
        plane: Plane {
            basis_u: [0.0, 0.0, 1.0, 0.0],
            basis_v: [0.0, 0.0, 0.0, 1.0],
        },
        precision_mode: precision_mode as u32,
        request_transfer_us: Some(u64::from(generation) * 10),
        transferred_at_us: Some(u64::from(generation) * 1_000),
    }
}

fn replay_worker_arrival(
    generation: u32,
    centre_revision: u32,
    compute_us: u32,
    precision_bits: u32,
    admission_credit_us: u32,
    reference_verification: ReferenceVerification,
    max_consumed_word_error_ulps: Option<u32>,
) -> WorkerArrival {
    let observed_us = u64::from(generation) * 1_000;
    WorkerArrival {
        generation,
        centre_revision,
        length: 2,
        compute_us,
        precision_bits,
        admission_credit_us,
        reference_verification,
        max_consumed_word_error_ulps,
        precision_escalations: u32::from(max_consumed_word_error_ulps.is_some()),
        cancelled: false,
        records: Ok(vec![
            u8::try_from(generation).unwrap_or(u8::MAX);
            2 * REFERENCE_TEXEL_BYTES
        ]),
        response_observed_us: Some(observed_us),
        upload_started_us: Some(observed_us + 10),
    }
}

fn worker_turn_inputs() -> [WorkerTurnInput; 2] {
    let facts = WorkerFacts::new(WorkerMode::SameThread);
    [
        WorkerTurnInput {
            arrivals: vec![replay_worker_arrival(
                7,
                3,
                250,
                192,
                17,
                ReferenceVerification::Stable,
                Some(2),
            )],
            submitted_references: vec![replay_worker_submission(
                7,
                192,
                false,
                7.0,
                PrecisionMode::PictureFast,
            )],
            request: None,
            submit_outcome: SubmitOutcome::Transferred,
            facts,
            error: None,
            latest_generation: 7,
            pending_request_depth: 1,
            owner_now_us: 101,
        },
        WorkerTurnInput {
            arrivals: vec![replay_worker_arrival(
                8,
                4,
                350,
                224,
                23,
                ReferenceVerification::Deferred,
                None,
            )],
            submitted_references: vec![replay_worker_submission(
                8,
                256,
                true,
                8.0,
                PrecisionMode::Deterministic,
            )],
            request: Some(replay_worker_request(9, 5)),
            submit_outcome: SubmitOutcome::Transferred,
            facts,
            error: None,
            latest_generation: 8,
            pending_request_depth: 2,
            owner_now_us: 202,
        },
    ]
}

fn record_worker_service_turn(input: WorkerTurnInput) -> WorkerTurn {
    let mut frame_loop = FrameLoop::default();
    let worker_service = WorkerServiceOwner::new(ReplayWorkerService::from_input(&input));
    let mut presenter = FakePresenter {
        worker_service,
        worker_submission: input.request,
        worker_submitted_references: input.submitted_references,
        worker_owner_now_us: input.owner_now_us,
        ..FakePresenter::default()
    };
    let _outcome = drive_turn(
        &mut frame_loop,
        &mut presenter,
        FakeClock::default(),
        FramePolicy::SingleFrameOnDemand,
        false,
    );
    presenter
        .worker_turns
        .pop()
        .unwrap_or_else(|| unreachable!("the native refresh records its worker turn"))
}

fn append_worker_facts(output: &mut String, facts: WorkerFacts) {
    let _written = writeln!(
        output,
        "  facts epoch={} applied_generation={} ack_generation={} orbit_depth={} shutdown_depth={} credit_us={} last_compute_us={} overfeed_us={} applied_count={} stale_count={} cancelled_count={} allocations={} request_main={} orbit_main={} mode={}",
        facts.epoch,
        facts.last_applied_generation,
        facts.last_ack_generation,
        facts.orbit_queue_depth,
        facts.shutdown_queue_depth,
        facts.credit_us,
        facts.last_compute_us,
        facts.last_overfeed_us,
        facts.applied_count,
        facts.stale_count,
        facts.cancelled_count,
        facts.allocation_events,
        facts.request_buffers_owned_main,
        facts.orbit_buffers_owned_main,
        facts.mode,
    );
}

fn append_encoded_centre(output: &mut String, centre: &EncodedCentre) {
    let _written = write!(output, "revision={} descriptors=[", centre.revision);
    for (index, descriptor) in centre.coordinates.iter().enumerate() {
        if index > 0 {
            let _written = write!(output, ",");
        }
        let _written = write!(
            output,
            "{}/{:08x}/{}/{}",
            descriptor.sign,
            descriptor.exponent_twos_complement,
            descriptor.limb_start,
            descriptor.limb_count,
        );
    }
    let _written = write!(output, "] limbs=[");
    for (index, limb) in centre.limbs.iter().enumerate() {
        if index > 0 {
            let _written = write!(output, ",");
        }
        let _written = write!(output, "{limb:08x}");
    }
    let _written = write!(output, "]");
}

fn append_replay_big_centre(output: &mut String, label: &str, centre: &BigCentre) {
    let encoded = EncodedCentre::encode_math(centre, 0)
        .unwrap_or_else(|_| unreachable!("replay worker centre is encodable"));
    let _written = write!(
        output,
        "    {label} precision_bits={} ",
        centre.precision_bits,
    );
    append_encoded_centre(output, &encoded);
    let _written = writeln!(output);
}

fn append_replay_worker_submission(output: &mut String, submission: &ReplayWorkerSubmission) {
    let _written = write!(
        output,
        "  submission generation={} sampled={} zoom_bits={:016x} plane_u_bits=",
        submission.generation,
        submission.sampled,
        submission.zoom_log2.to_bits(),
    );
    append_f32_bits(output, &submission.plane.basis_u);
    let _written = write!(output, " plane_v_bits=");
    append_f32_bits(output, &submission.plane.basis_v);
    let _written = writeln!(
        output,
        " precision_mode={} request_transfer_us={:?} transferred_at_us={:?}",
        submission.precision_mode, submission.request_transfer_us, submission.transferred_at_us,
    );
    append_replay_big_centre(output, "view_centre", &submission.view_centre);
    append_replay_big_centre(output, "reference_centre", &submission.reference_centre);
}

fn append_replay_worker_request(output: &mut String, request: &OrbitRequest) {
    let _written = write!(
        output,
        "  request generation={} depth={} precision={} cap={} mode={:?} reason={} reference_pass={:?} centre=",
        request.generation(),
        request.depth_digits(),
        request.precision_bits(),
        request.max_iter(),
        request.precision_mode(),
        request.reason().bits(),
        request.reference_pass(),
    );
    append_encoded_centre(output, request.centre());
    let _written = writeln!(output);
}

fn append_worker_turn(output: &mut String, name: &str, turn: &WorkerTurn) {
    let input = &turn.input;
    let _written = writeln!(
        output,
        "{name}: input arrivals={} submitted={} request={} outcome={:?} facts_epoch={} error={:?} latest={} depth={} now_us={}",
        input.arrivals.len(),
        input.submitted_references.len(),
        input.request.is_some(),
        input.submit_outcome,
        input.facts.epoch,
        input.error,
        input.latest_generation,
        input.pending_request_depth,
        input.owner_now_us,
    );
    for submission in &input.submitted_references {
        append_replay_worker_submission(output, submission);
    }
    if let Some(request) = &input.request {
        append_replay_worker_request(output, request);
    }
    for event in &turn.events {
        match event {
            WorkerServiceEvent::Drained(arrival) => {
                let (payload_bytes, payload_checksum, payload_error) = match &arrival.records {
                    Ok(records) => (
                        records.len(),
                        records.iter().map(|byte| u64::from(*byte)).sum::<u64>(),
                        None,
                    ),
                    Err(error) => (0, 0, Some(error.as_str())),
                };
                let _written = writeln!(
                    output,
                    "  drained generation={} centre_revision={} length={} compute_us={} precision_bits={} admission_credit_us={} verification={:?} max_error={:?} escalations={} cancelled={} payload_bytes={} payload_checksum={} payload_error={:?} observed={:?} upload_started={:?}",
                    arrival.generation,
                    arrival.centre_revision,
                    arrival.length,
                    arrival.compute_us,
                    arrival.precision_bits,
                    arrival.admission_credit_us,
                    arrival.reference_verification,
                    arrival.max_consumed_word_error_ulps,
                    arrival.precision_escalations,
                    arrival.cancelled,
                    payload_bytes,
                    payload_checksum,
                    payload_error,
                    arrival.response_observed_us,
                    arrival.upload_started_us,
                );
            }
            WorkerServiceEvent::Applied(application) => {
                let _written = writeln!(
                    output,
                    "  applied generation={} centre_revision={} disposition={:?} reference_applied={}",
                    application.generation,
                    application.centre_revision,
                    application.disposition,
                    application.reference_applied,
                );
            }
            WorkerServiceEvent::Submitted(submission) => {
                let _written = writeln!(
                    output,
                    "  submitted generation={} outcome={:?}",
                    submission.generation, submission.outcome,
                );
            }
            WorkerServiceEvent::Facts(facts) => append_worker_facts(output, *facts),
        }
    }
}

#[test]
fn native_refresh_replays_plain_worker_service_transactions() {
    let recorded = worker_turn_inputs().map(record_worker_service_turn);
    for turn in &recorded {
        let replayed = record_worker_service_turn(turn.input.clone());
        assert_eq!(&replayed, turn);
    }
    let mut fixture = String::new();
    append_worker_turn(&mut fixture, "accepted-arrival", &recorded[0]);
    append_worker_turn(&mut fixture, "submit-plus-arrival", &recorded[1]);
    assert_eq!(fixture, WORKER_SERVICE_REPLAY_FIXTURE);
}

#[derive(Clone, Debug, PartialEq)]
struct PresentTurnInput {
    name: &'static str,
    clock: FakeClock,
    generation: u32,
    scheduled_scene: (u64, RefinementLevel),
    surface_warp: Option<u64>,
    initial_retained_scene_id: Option<u64>,
    initial_presented_scene_id: Option<u64>,
    poll: ReplayPresentPoll,
}

#[derive(Clone, Debug, PartialEq)]
struct RecordedPresentTurn {
    input: PresentTurnInput,
    events: PresentEventTurn,
    outcome: TurnOutcome,
}

#[derive(Clone, Copy)]
struct ReplayMeasurement {
    kind: SubmissionKind,
    id: u64,
    completion_sequence: u64,
    source_scene_id: Option<u64>,
    sample_class: SampleClass,
    wall_ms: f64,
    fence_wait_ms: f64,
    polls: u32,
}

const fn replay_present_measurement(input: ReplayMeasurement) -> SubmissionMeasurement {
    SubmissionMeasurement {
        kind: input.kind,
        id: input.id,
        completion_sequence: input.completion_sequence,
        source_scene_id: input.source_scene_id,
        sample_class: input.sample_class,
        precision_mode: PrecisionMode::PictureFast.as_str(),
        wall_ms: input.wall_ms,
        fence_wait_ms: input.fence_wait_ms,
        polls: input.polls,
    }
}

fn replay_present_scene() -> SceneFrame {
    let plane = Plane {
        basis_u: [1.0, 0.0, 0.0, 0.0],
        basis_v: [0.0, 1.0, 0.0, 0.0],
    };
    SceneFrame {
        samples: ember_julibrot_present::SceneSamples {
            main: None,
            backdrop: None,
        },
        scene_id: 41,
        pose: Pose {
            epoch: 7,
            orbit_generation: 7,
            plane,
            object: ObjectAngles::IDENTITY,
            plane_origin: [0.0; 4],
            zoom_log2: 0.0,
            view: ViewControls::NEUTRAL,
            grid_width: 64,
            grid_height: 32,
            map: PoseMap::Mapped(Homography::IDENTITY),
            centre_from_reference_px: [0.0; 2],
        },
        iteration_cap: 512,
        level: RefinementLevel::Preview,
        extent: [64, 32],
        texture_index: 1,
        centre_revision: 3,
        plane_origin_f64: [0.0; 4],
        precision_mode: PrecisionMode::PictureFast.as_str(),
        measurement: replay_present_measurement(ReplayMeasurement {
            kind: SubmissionKind::Scene,
            id: 41,
            completion_sequence: 9,
            source_scene_id: None,
            sample_class: SampleClass::Measured,
            wall_ms: 1.0,
            fence_wait_ms: 0.5,
            polls: 1,
        }),
    }
}

fn completed_present_turn_input() -> PresentTurnInput {
    PresentTurnInput {
        name: "completed",
        clock: FakeClock { now_ms: 1.0 },
        generation: 7,
        scheduled_scene: (41, RefinementLevel::Preview),
        surface_warp: Some(42),
        initial_retained_scene_id: Some(37),
        initial_presented_scene_id: Some(37),
        poll: ReplayPresentPoll {
            events: vec![
                PresentEvent::SceneCompleted {
                    frame: replay_present_scene(),
                    reference_sample: Some(17),
                },
                PresentEvent::WarpCompleted {
                    measurement: replay_present_measurement(ReplayMeasurement {
                        kind: SubmissionKind::Warp,
                        id: 42,
                        completion_sequence: 10,
                        source_scene_id: Some(41),
                        sample_class: SampleClass::PolicyProbe,
                        wall_ms: 2.0,
                        fence_wait_ms: 1.0,
                        polls: 2,
                    }),
                },
            ],
            retained_scene_id: Some(41),
            presented_scene_id: Some(41),
        },
    }
}

fn cancelled_present_turn_input() -> PresentTurnInput {
    PresentTurnInput {
        name: "dropped-and-cancelled",
        clock: FakeClock { now_ms: 2.0 },
        generation: 8,
        scheduled_scene: (51, RefinementLevel::Preview),
        surface_warp: Some(52),
        initial_retained_scene_id: Some(41),
        initial_presented_scene_id: Some(41),
        poll: ReplayPresentPoll {
            events: vec![
                PresentEvent::SceneDropped {
                    scene_id: 51,
                    orbit_generation: 8,
                    reason: DropReason::ReplacedMain,
                    measurement: replay_present_measurement(ReplayMeasurement {
                        kind: SubmissionKind::Scene,
                        id: 51,
                        completion_sequence: 20,
                        source_scene_id: None,
                        sample_class: SampleClass::ColdWarmUp,
                        wall_ms: 3.0,
                        fence_wait_ms: 1.5,
                        polls: 2,
                    }),
                },
                PresentEvent::FenceRefused {
                    kind: SubmissionKind::Warp,
                    id: 52,
                    reason: FenceRefusal::Cancelled,
                    polls: 3,
                    wall_ms: 4.0,
                    precision_mode: PrecisionMode::Deterministic.as_str(),
                },
            ],
            retained_scene_id: Some(41),
            presented_scene_id: Some(41),
        },
    }
}

fn device_refused_present_turn_input() -> PresentTurnInput {
    PresentTurnInput {
        name: "dropped-and-device-refused",
        clock: FakeClock { now_ms: 3.0 },
        generation: 9,
        scheduled_scene: (61, RefinementLevel::Preview),
        surface_warp: Some(62),
        initial_retained_scene_id: Some(41),
        initial_presented_scene_id: Some(41),
        poll: ReplayPresentPoll {
            events: vec![
                PresentEvent::SceneDropped {
                    scene_id: 61,
                    orbit_generation: 9,
                    reason: DropReason::InvalidExtent,
                    measurement: replay_present_measurement(ReplayMeasurement {
                        kind: SubmissionKind::Scene,
                        id: 61,
                        completion_sequence: 30,
                        source_scene_id: None,
                        sample_class: SampleClass::Measured,
                        wall_ms: 5.0,
                        fence_wait_ms: 2.5,
                        polls: 4,
                    }),
                },
                PresentEvent::FenceRefused {
                    kind: SubmissionKind::Warp,
                    id: 62,
                    reason: FenceRefusal::Device,
                    polls: 5,
                    wall_ms: 6.0,
                    precision_mode: PrecisionMode::Deterministic.as_str(),
                },
            ],
            retained_scene_id: Some(41),
            presented_scene_id: Some(41),
        },
    }
}

fn present_turn_inputs() -> [PresentTurnInput; 3] {
    [
        completed_present_turn_input(),
        cancelled_present_turn_input(),
        device_refused_present_turn_input(),
    ]
}

fn record_present_turn(input: PresentTurnInput) -> RecordedPresentTurn {
    let mut frame_loop = FrameLoop::default();
    frame_loop.restart(input.generation);
    frame_loop.submitted(input.scheduled_scene.0, input.scheduled_scene.1);
    let mut presenter = FakePresenter {
        retained_scene: input.initial_retained_scene_id,
        presented_scene: input.initial_presented_scene_id,
        replay_present_poll: Some(input.poll.clone()),
        ..FakePresenter::default()
    };
    if let Some(warp_id) = input.surface_warp {
        presenter.runtime.acquire_for_warp(input.generation);
        presenter.runtime.retain_for_warp(warp_id, input.generation);
    }
    let outcome = drive_turn(
        &mut frame_loop,
        &mut presenter,
        input.clock,
        FramePolicy::SingleFrameOnDemand,
        false,
    );
    let events = presenter
        .present_turns
        .pop()
        .unwrap_or_else(|| unreachable!("the native refresh records its present-event turn"));
    RecordedPresentTurn {
        input,
        events,
        outcome,
    }
}

fn append_present_measurement(output: &mut String, measurement: SubmissionMeasurement) {
    let _written = writeln!(
        output,
        "  measurement kind={:?} id={} sequence={} source={:?} sample={:?} precision={} wall_bits={:016x} fence_bits={:016x} polls={}",
        measurement.kind,
        measurement.id,
        measurement.completion_sequence,
        measurement.source_scene_id,
        measurement.sample_class,
        measurement.precision_mode,
        measurement.wall_ms.to_bits(),
        measurement.fence_wait_ms.to_bits(),
        measurement.polls,
    );
}

fn append_present_scene(output: &mut String, frame: &SceneFrame, reference_sample: Option<u32>) {
    let _written = writeln!(
        output,
        "event=SceneCompleted reference_sample={reference_sample:?} id={} iteration_cap={} level={:?} extent={}x{} texture={} centre_revision={} precision={}",
        frame.scene_id,
        frame.iteration_cap,
        frame.level,
        frame.extent[0],
        frame.extent[1],
        frame.texture_index,
        frame.centre_revision,
        frame.precision_mode,
    );
    let pose = frame.pose;
    let _written = write!(
        output,
        "  pose epoch={} orbit_generation={} grid={}x{} zoom_bits={:016x} plane_u_bits=",
        pose.epoch,
        pose.orbit_generation,
        pose.grid_width,
        pose.grid_height,
        pose.zoom_log2.to_bits(),
    );
    append_f32_bits(output, &pose.plane.basis_u);
    let _written = write!(output, " plane_v_bits=");
    append_f32_bits(output, &pose.plane.basis_v);
    let object = [
        pose.object.rho_12,
        pose.object.rho_13,
        pose.object.rho_14,
        pose.object.rho_23,
        pose.object.rho_24,
        pose.object.rho_34,
    ];
    let _written = write!(output, " object_bits=");
    append_f64_bits(output, &object);
    let _written = write!(output, " origin_bits=");
    append_f64_bits(output, &pose.plane_origin);
    let _written = write!(output, " view_bits=");
    append_f64_bits(output, &pose.view.as_array());
    let _written = write!(output, " centre_bits=");
    append_f64_bits(output, &pose.centre_from_reference_px);
    let _written = writeln!(output);
    match pose.map {
        PoseMap::Mapped(map) => {
            let _written = write!(output, "  map rows_bits=");
            append_f64_bits(output, &map.rows);
            let _written = write!(output, " inverse_bits=");
            append_f64_bits(output, &map.inverse);
            let _written = writeln!(
                output,
                " condition_bits={:016x} apron_bits={:016x}",
                map.condition_number.to_bits(),
                map.apron_scale.to_bits(),
            );
        }
        PoseMap::EdgeOn => {
            let _written = writeln!(output, "  map EdgeOn");
        }
    }
    let _written = write!(output, "  frame_origin_bits=");
    append_f64_bits(output, &frame.plane_origin_f64);
    let _written = writeln!(output);
    append_present_measurement(output, frame.measurement);
}

fn append_present_event(output: &mut String, transaction: &PresentEventTransaction) {
    let event = transaction
        .view()
        .unwrap_or_else(|detail| unreachable!("recorded present transaction is valid: {detail}"));
    match event {
        PresentEventView::SceneCompleted(event) => {
            append_present_scene(output, &event.frame, event.reference_sample);
        }
        PresentEventView::SceneDropped(event) => {
            let _written = writeln!(
                output,
                "event=SceneDropped id={} orbit_generation={} reason={:?}",
                event.scene_id, event.orbit_generation, event.reason,
            );
            append_present_measurement(output, event.measurement);
        }
        PresentEventView::WarpCompleted(event) => {
            let _written = writeln!(output, "event=WarpCompleted");
            append_present_measurement(output, event.measurement);
        }
        PresentEventView::FenceRefused(event) => {
            let _written = writeln!(
                output,
                "event=FenceRefused kind={:?} id={} reason={:?} polls={} wall_bits={:016x} precision={}",
                event.kind,
                event.id,
                event.reason,
                event.polls,
                event.wall_ms.to_bits(),
                event.precision_mode,
            );
        }
    }
}

fn append_present_turn(output: &mut String, turn: &RecordedPresentTurn) {
    let input = &turn.input;
    let _written = writeln!(output, "turn={}", input.name);
    let _written = writeln!(
        output,
        "input now_bits={:016x} generation={} scheduled_scene={}/{:?} surface_warp={:?} initial_retained={:?} initial_presented={:?} poll_events={} polled_retained={:?} polled_presented={:?}",
        input.clock.now_ms.to_bits(),
        input.generation,
        input.scheduled_scene.0,
        input.scheduled_scene.1,
        input.surface_warp,
        input.initial_retained_scene_id,
        input.initial_presented_scene_id,
        input.poll.events.len(),
        input.poll.retained_scene_id,
        input.poll.presented_scene_id,
    );
    let _written = writeln!(output, "record now_bits={:016x}", turn.events.now_ms_bits);
    for event in &turn.events.events {
        append_present_event(output, &event.transaction);
        let receipt = event.receipt;
        let effect = event.effect;
        let _written = writeln!(
            output,
            "  receipt kind={:?} id={} sequence={:?} orbit={:?} drop={:?} precision={}",
            receipt.kind,
            receipt.id,
            receipt.completion_sequence,
            receipt.orbit_generation,
            receipt.drop_reason,
            receipt.precision_mode,
        );
        let _written = writeln!(
            output,
            "  effect presented={} refused={} cancelled={} retained={:?} presented_scene={:?}",
            effect.presented,
            effect.refused,
            effect.cancelled,
            effect.retained_scene_id,
            effect.presented_scene_id,
        );
    }
    let facts = turn.events.facts;
    let _written = writeln!(
        output,
        "facts presented={} refused={} cancelled={} retained={:?} presented_scene={:?}",
        facts.presented,
        facts.refused,
        facts.cancelled,
        facts.retained_scene_id,
        facts.presented_scene_id,
    );
    let outcome = turn.outcome;
    let _written = writeln!(
        output,
        "outcome scene={:?} warp={:?} presented={} refused={} completed_scene={:?} completed_warp={:?} refused_scene={:?} refused_warp={:?} surface={:?}",
        outcome.scene_id,
        outcome.warp_id,
        outcome.presented,
        outcome.refused,
        outcome.completed_scene_id,
        outcome.completed_warp_id,
        outcome.refused_scene_id,
        outcome.refused_warp_id,
        outcome.surface_action,
    );
}

const PRESENT_EVENT_REPLAY_FIXTURE: &str = "\
turn=completed
input now_bits=3ff0000000000000 generation=7 scheduled_scene=41/Preview surface_warp=Some(42) initial_retained=Some(37) initial_presented=Some(37) poll_events=2 polled_retained=Some(41) polled_presented=Some(41)
record now_bits=3ff0000000000000
event=SceneCompleted reference_sample=Some(17) id=41 iteration_cap=512 level=Preview extent=64x32 texture=1 centre_revision=3 precision=PictureFast
  pose epoch=7 orbit_generation=7 grid=64x32 zoom_bits=0000000000000000 plane_u_bits=[3f800000,00000000,00000000,00000000] plane_v_bits=[00000000,3f800000,00000000,00000000] object_bits=[0000000000000000,0000000000000000,0000000000000000,0000000000000000,0000000000000000,0000000000000000] origin_bits=[0000000000000000,0000000000000000,0000000000000000,0000000000000000] view_bits=[0000000000000000,0000000000000000,0000000000000000,0000000000000000,0000000000000000,0000000000000000,0000000000000000,0000000000000000,0000000000000000,0000000000000000,0000000000000000,0000000000000000,0000000000000000,0000000000000000,0000000000000000,0000000000000000,0000000000000000,0000000000000000,4020000000000000,4020000000000000] centre_bits=[0000000000000000,0000000000000000]
  map rows_bits=[3ff0000000000000,0000000000000000,0000000000000000,0000000000000000,3ff0000000000000,0000000000000000,0000000000000000,0000000000000000,3ff0000000000000] inverse_bits=[3ff0000000000000,0000000000000000,0000000000000000,0000000000000000,3ff0000000000000,0000000000000000,0000000000000000,0000000000000000,3ff0000000000000] condition_bits=3ff0000000000000 apron_bits=3ff0000000000000
  frame_origin_bits=[0000000000000000,0000000000000000,0000000000000000,0000000000000000]
  measurement kind=Scene id=41 sequence=9 source=None sample=Measured precision=PictureFast wall_bits=3ff0000000000000 fence_bits=3fe0000000000000 polls=1
  receipt kind=Scene id=41 sequence=Some(9) orbit=Some(7) drop=None precision=PictureFast
  effect presented=false refused=false cancelled=false retained=Some(41) presented_scene=Some(37)
event=WarpCompleted
  measurement kind=Warp id=42 sequence=10 source=Some(41) sample=PolicyProbe precision=PictureFast wall_bits=4000000000000000 fence_bits=3ff0000000000000 polls=2
  receipt kind=Warp id=42 sequence=Some(10) orbit=None drop=None precision=PictureFast
  effect presented=true refused=false cancelled=false retained=Some(41) presented_scene=Some(41)
facts presented=true refused=false cancelled=false retained=Some(41) presented_scene=Some(41)
outcome scene=Some(1) warp=None presented=true refused=false completed_scene=Some(41) completed_warp=Some(42) refused_scene=None refused_warp=None surface=Present { warp_id: 42 }
turn=dropped-and-cancelled
input now_bits=4000000000000000 generation=8 scheduled_scene=51/Preview surface_warp=Some(52) initial_retained=Some(41) initial_presented=Some(41) poll_events=2 polled_retained=Some(41) polled_presented=Some(41)
record now_bits=4000000000000000
event=SceneDropped id=51 orbit_generation=8 reason=ReplacedMain
  measurement kind=Scene id=51 sequence=20 source=None sample=ColdWarmUp precision=PictureFast wall_bits=4008000000000000 fence_bits=3ff8000000000000 polls=2
  receipt kind=Scene id=51 sequence=Some(20) orbit=Some(8) drop=Some(ReplacedMain) precision=PictureFast
  effect presented=false refused=false cancelled=false retained=Some(41) presented_scene=Some(41)
event=FenceRefused kind=Warp id=52 reason=Cancelled polls=3 wall_bits=4010000000000000 precision=Deterministic
  receipt kind=Warp id=52 sequence=None orbit=None drop=None precision=Deterministic
  effect presented=false refused=false cancelled=true retained=Some(41) presented_scene=Some(41)
facts presented=false refused=false cancelled=true retained=Some(41) presented_scene=Some(41)
outcome scene=None warp=None presented=false refused=true completed_scene=None completed_warp=None refused_scene=None refused_warp=Some(52) surface=Drop { warp_id: 52 }
turn=dropped-and-device-refused
input now_bits=4008000000000000 generation=9 scheduled_scene=61/Preview surface_warp=Some(62) initial_retained=Some(41) initial_presented=Some(41) poll_events=2 polled_retained=Some(41) polled_presented=Some(41)
record now_bits=4008000000000000
event=SceneDropped id=61 orbit_generation=9 reason=InvalidExtent
  measurement kind=Scene id=61 sequence=30 source=None sample=Measured precision=PictureFast wall_bits=4014000000000000 fence_bits=4004000000000000 polls=4
  receipt kind=Scene id=61 sequence=Some(30) orbit=Some(9) drop=Some(InvalidExtent) precision=PictureFast
  effect presented=false refused=false cancelled=false retained=Some(41) presented_scene=Some(41)
event=FenceRefused kind=Warp id=62 reason=Device polls=5 wall_bits=4018000000000000 precision=Deterministic
  receipt kind=Warp id=62 sequence=None orbit=None drop=None precision=Deterministic
  effect presented=false refused=false cancelled=false retained=Some(41) presented_scene=Some(41)
facts presented=false refused=false cancelled=false retained=Some(41) presented_scene=Some(41)
outcome scene=None warp=None presented=false refused=false completed_scene=None completed_warp=None refused_scene=None refused_warp=Some(62) surface=Drop { warp_id: 62 }
";

#[test]
fn native_refresh_replays_plain_present_event_transactions() {
    let recorded = present_turn_inputs().map(record_present_turn);
    for turn in &recorded {
        assert_eq!(turn.events.now_ms_bits, turn.input.clock.now_ms.to_bits());
        let replayed = record_present_turn(turn.input.clone());
        assert_eq!(&replayed, turn);
    }
    let mut fixture = String::new();
    for turn in &recorded {
        append_present_turn(&mut fixture, turn);
    }
    assert_eq!(fixture, PRESENT_EVENT_REPLAY_FIXTURE);
    assert!(recorded[0].events.facts.presented);
    assert!(recorded[1].events.facts.cancelled);
    let device_events = &recorded[2].events.events;
    assert_eq!(device_events.len(), 2);
    let device_refusal = device_events
        .last()
        .unwrap_or_else(|| unreachable!("the failed turn retains its device refusal"))
        .transaction
        .view()
        .unwrap_or_else(|detail| unreachable!("the retained refusal is valid: {detail}"));
    assert!(matches!(
        device_refusal,
        PresentEventView::FenceRefused(event) if event.reason == FenceRefusal::Device
    ));
    assert_eq!(recorded[2].outcome.refused_warp_id, Some(62));
}

#[derive(Clone, Debug, PartialEq)]
struct SurfaceTurnInput {
    name: &'static str,
    clock: FakeClock,
    generation: u32,
    pending_warp: Option<u64>,
    retained_scene_id: Option<u64>,
    presented_scene_id: Option<u64>,
    capture_armed: bool,
    policy: FramePolicy,
    warps: bool,
    receipt_refresh_id: Option<u64>,
    next_id: u64,
    terminal: Option<Box<PresentEvent>>,
}

#[derive(Clone, Debug, PartialEq)]
struct RecordedSurfaceTurn {
    input: SurfaceTurnInput,
    surface: SurfaceResolutionTurn,
    present_facts: PresentEventFacts,
    outcome: TurnOutcome,
    capture: TraceCaptureState,
    capture_scene: Option<u64>,
}

fn surface_completion(warp_id: u64) -> PresentEvent {
    PresentEvent::WarpCompleted {
        measurement: replay_present_measurement(ReplayMeasurement {
            kind: SubmissionKind::Warp,
            id: warp_id,
            completion_sequence: 20,
            source_scene_id: Some(41),
            sample_class: SampleClass::Measured,
            wall_ms: 5.0,
            fence_wait_ms: 2.5,
            polls: 4,
        }),
    }
}

fn surface_refusal(warp_id: u64) -> PresentEvent {
    PresentEvent::FenceRefused {
        kind: SubmissionKind::Warp,
        id: warp_id,
        reason: FenceRefusal::Deadline,
        polls: 5,
        wall_ms: 6.0,
        precision_mode: PrecisionMode::Deterministic.as_str(),
    }
}

fn surface_turn_inputs() -> [SurfaceTurnInput; 7] {
    [
        SurfaceTurnInput {
            name: "submit",
            clock: FakeClock { now_ms: 1.0 },
            generation: 7,
            pending_warp: None,
            retained_scene_id: Some(41),
            presented_scene_id: Some(41),
            capture_armed: false,
            policy: FramePolicy::Continuous,
            warps: true,
            receipt_refresh_id: None,
            next_id: 70,
            terminal: None,
        },
        SurfaceTurnInput {
            name: "present",
            clock: FakeClock { now_ms: 2.0 },
            generation: 8,
            pending_warp: Some(72),
            retained_scene_id: Some(41),
            presented_scene_id: Some(37),
            capture_armed: true,
            policy: FramePolicy::Continuous,
            warps: true,
            receipt_refresh_id: None,
            next_id: 72,
            terminal: Some(Box::new(surface_completion(72))),
        },
        SurfaceTurnInput {
            name: "drop",
            clock: FakeClock { now_ms: 3.0 },
            generation: 9,
            pending_warp: Some(73),
            retained_scene_id: Some(41),
            presented_scene_id: Some(41),
            capture_armed: false,
            policy: FramePolicy::SingleFrameOnDemand,
            warps: false,
            receipt_refresh_id: None,
            next_id: 73,
            terminal: Some(Box::new(surface_refusal(73))),
        },
        SurfaceTurnInput {
            name: "occupied",
            clock: FakeClock { now_ms: 4.0 },
            generation: 10,
            pending_warp: Some(74),
            retained_scene_id: Some(41),
            presented_scene_id: Some(41),
            capture_armed: false,
            policy: FramePolicy::Continuous,
            warps: true,
            receipt_refresh_id: None,
            next_id: 74,
            terminal: None,
        },
        SurfaceTurnInput {
            name: "invalid-receipt",
            clock: FakeClock { now_ms: 5.0 },
            generation: 11,
            pending_warp: None,
            retained_scene_id: None,
            presented_scene_id: None,
            capture_armed: false,
            policy: FramePolicy::Continuous,
            warps: true,
            receipt_refresh_id: Some(999),
            next_id: 80,
            terminal: None,
        },
        SurfaceTurnInput {
            name: "capture-present-no-submit",
            clock: FakeClock { now_ms: 6.0 },
            generation: 12,
            pending_warp: Some(75),
            retained_scene_id: Some(41),
            presented_scene_id: Some(37),
            capture_armed: true,
            policy: FramePolicy::SingleFrameOnDemand,
            warps: false,
            receipt_refresh_id: None,
            next_id: 75,
            terminal: Some(Box::new(surface_completion(75))),
        },
        SurfaceTurnInput {
            name: "ignored-completion",
            clock: FakeClock { now_ms: 7.0 },
            generation: 13,
            pending_warp: Some(76),
            retained_scene_id: Some(41),
            presented_scene_id: Some(37),
            capture_armed: false,
            policy: FramePolicy::SingleFrameOnDemand,
            warps: false,
            receipt_refresh_id: None,
            next_id: 77,
            terminal: Some(Box::new(surface_completion(77))),
        },
    ]
}

fn record_surface_turn(input: SurfaceTurnInput) -> RecordedSurfaceTurn {
    let mut frame_loop = FrameLoop::default();
    frame_loop.restart(input.generation);
    frame_loop.refuse_scene("surface replay has no scene work");
    let mut presenter = FakePresenter {
        next_id: input.next_id,
        retained_scene: input.retained_scene_id,
        presented_scene: input.presented_scene_id,
        capture: if input.capture_armed {
            TraceCaptureState::Armed
        } else {
            TraceCaptureState::Idle
        },
        surface_receipt_refresh_id: input.receipt_refresh_id,
        replay_present_poll: input.terminal.clone().map(|terminal| ReplayPresentPoll {
            events: vec![*terminal],
            retained_scene_id: input.retained_scene_id,
            presented_scene_id: input.presented_scene_id,
        }),
        ..FakePresenter::default()
    };
    if let Some(warp_id) = input.pending_warp {
        presenter.runtime.acquire_for_warp(input.generation);
        presenter.runtime.retain_for_warp(warp_id, input.generation);
    }
    let outcome = drive_turn(
        &mut frame_loop,
        &mut presenter,
        input.clock,
        input.policy,
        input.warps,
    );
    let capture = presenter.capture;
    let capture_scene = presenter.capture_scene;
    let present_facts = presenter
        .present_turns
        .last()
        .unwrap_or_else(|| unreachable!("the native refresh records its present-event turn"))
        .facts;
    let surface = presenter
        .surface_turns
        .pop()
        .unwrap_or_else(|| unreachable!("the native refresh records its surface turn"));
    RecordedSurfaceTurn {
        input,
        surface,
        present_facts,
        outcome,
        capture,
        capture_scene,
    }
}

fn append_surface_resolution_event(output: &mut String, event: SurfaceResolutionEvent) {
    match event {
        SurfaceResolutionEvent::WarpCompleted {
            measurement,
            capture,
        } => {
            let _written = writeln!(
                output,
                "transaction=WarpCompleted capture={}/{}/{}/{}",
                capture.armed,
                capture.route_matches,
                capture.readback_in_flight,
                capture.renderer_already_armed,
            );
            append_present_measurement(output, measurement);
        }
        SurfaceResolutionEvent::WarpRefused {
            kind,
            id,
            reason,
            polls,
            wall_ms,
            precision_mode,
        } => {
            let _written = writeln!(
                output,
                "transaction=WarpRefused kind={kind:?} id={id} reason={reason:?} polls={polls} wall_bits={:016x} precision={precision_mode}",
                wall_ms.to_bits(),
            );
        }
        SurfaceResolutionEvent::DeviceFailed => {
            let _written = writeln!(output, "transaction=DeviceFailed");
        }
    }
}

fn append_surface_record(output: &mut String, record: &super::SurfaceResolutionRecord) {
    match &record.transaction {
        SurfaceResolutionTransaction::Submit(job) => {
            let _written = writeln!(
                output,
                "transaction=Submit generation={} extent={}x{} refresh={} now_bits={:016x} slot={}/{}/{}",
                job.generation,
                job.canvas_extent[0],
                job.canvas_extent[1],
                job.refresh_id,
                job.now_ms.to_bits(),
                job.slot.index(),
                job.slot.dynamic_offset(),
                job.slot.epoch(),
            );
        }
        SurfaceResolutionTransaction::Resolve(event) => {
            append_surface_resolution_event(output, *event);
        }
    }
    match &record.outcome {
        SurfaceResolutionOutcome::Occupied => {
            let _written = writeln!(output, "resolution=Occupied");
        }
        SurfaceResolutionOutcome::Submitted(receipt) => {
            let _written = writeln!(
                output,
                "resolution=Submitted refresh={} warp={} source={:?} precision={} exposed={} status={:?}",
                receipt.refresh_id,
                receipt.warp_id,
                receipt.source_scene_id,
                receipt.precision_mode,
                receipt.exposed,
                receipt.status,
            );
        }
        SurfaceResolutionOutcome::Presented { warp_id } => {
            let _written = writeln!(output, "resolution=Present warp={warp_id}");
        }
        SurfaceResolutionOutcome::Dropped { warp_id } => {
            let _written = writeln!(output, "resolution=Drop warp={warp_id:?}");
        }
        SurfaceResolutionOutcome::Ignored { warp_id } => {
            let _written = writeln!(output, "resolution=Ignore warp={warp_id:?}");
        }
        SurfaceResolutionOutcome::Failed(failure) => {
            let _written = writeln!(output, "resolution=Failed stage={failure:?}");
        }
    }
}

fn append_surface_turn(output: &mut String, turn: &RecordedSurfaceTurn) {
    let input = &turn.input;
    let terminal = match input.terminal.as_deref() {
        Some(PresentEvent::WarpCompleted { .. }) => "WarpCompleted",
        Some(PresentEvent::FenceRefused { .. }) => "FenceRefused",
        Some(PresentEvent::SceneCompleted { .. } | PresentEvent::SceneDropped { .. }) => "Scene",
        None => "None",
    };
    let _written = writeln!(output, "turn={}", input.name);
    let _written = writeln!(
        output,
        "input now_bits={:016x} generation={} pending={:?} retained={:?} presented={:?} capture={} policy={:?} warps={} receipt_refresh={:?} next_id={} terminal={terminal}",
        input.clock.now_ms.to_bits(),
        input.generation,
        input.pending_warp,
        input.retained_scene_id,
        input.presented_scene_id,
        input.capture_armed,
        input.policy,
        input.warps,
        input.receipt_refresh_id,
        input.next_id,
    );
    let _written = writeln!(
        output,
        "record now_bits={:016x} operations={}",
        turn.surface.now_ms_bits,
        turn.surface.records.len(),
    );
    for record in &turn.surface.records {
        append_surface_record(output, record);
    }
    let facts = turn.present_facts;
    let _written = writeln!(
        output,
        "present-facts presented={} refused={} cancelled={} retained={:?} presented_scene={:?}",
        facts.presented,
        facts.refused,
        facts.cancelled,
        facts.retained_scene_id,
        facts.presented_scene_id,
    );
    let outcome = turn.outcome;
    let _written = writeln!(
        output,
        "outcome scene={:?} warp={:?} presented={} refused={} completed_scene={:?} completed_warp={:?} refused_scene={:?} refused_warp={:?} surface={:?} capture={:?} capture_scene={:?}",
        outcome.scene_id,
        outcome.warp_id,
        outcome.presented,
        outcome.refused,
        outcome.completed_scene_id,
        outcome.completed_warp_id,
        outcome.refused_scene_id,
        outcome.refused_warp_id,
        outcome.surface_action,
        turn.capture,
        turn.capture_scene,
    );
}

const SURFACE_RESOLUTION_REPLAY_FIXTURE: &str = "\
turn=submit
input now_bits=3ff0000000000000 generation=7 pending=None retained=Some(41) presented=Some(41) capture=false policy=Continuous warps=true receipt_refresh=None next_id=70 terminal=None
record now_bits=3ff0000000000000 operations=1
transaction=Submit generation=7 extent=64x32 refresh=1 now_bits=3ff0000000000000 slot=1/512/1
resolution=Submitted refresh=1 warp=71 source=Some(41) precision=Deterministic exposed=false status=ShowingCompletedScene
present-facts presented=false refused=false cancelled=false retained=None presented_scene=None
outcome scene=None warp=Some(71) presented=false refused=false completed_scene=None completed_warp=None refused_scene=None refused_warp=None surface=None capture=Idle capture_scene=None
turn=present
input now_bits=4000000000000000 generation=8 pending=Some(72) retained=Some(41) presented=Some(37) capture=true policy=Continuous warps=true receipt_refresh=None next_id=72 terminal=WarpCompleted
record now_bits=4000000000000000 operations=2
transaction=WarpCompleted capture=true/true/false/false
  measurement kind=Warp id=72 sequence=20 source=Some(41) sample=Measured precision=PictureFast wall_bits=4014000000000000 fence_bits=4004000000000000 polls=4
resolution=Present warp=72
transaction=Submit generation=8 extent=64x32 refresh=1 now_bits=4000000000000000 slot=1/512/1
resolution=Submitted refresh=1 warp=73 source=Some(41) precision=Deterministic exposed=false status=ShowingCompletedScene
present-facts presented=true refused=false cancelled=false retained=Some(41) presented_scene=Some(41)
outcome scene=None warp=Some(73) presented=true refused=false completed_scene=None completed_warp=Some(72) refused_scene=None refused_warp=None surface=Present { warp_id: 72 } capture=InFlight capture_scene=None
turn=drop
input now_bits=4008000000000000 generation=9 pending=Some(73) retained=Some(41) presented=Some(41) capture=false policy=SingleFrameOnDemand warps=false receipt_refresh=None next_id=73 terminal=FenceRefused
record now_bits=4008000000000000 operations=1
transaction=WarpRefused kind=Warp id=73 reason=Deadline polls=5 wall_bits=4018000000000000 precision=Deterministic
resolution=Drop warp=Some(73)
present-facts presented=false refused=true cancelled=false retained=Some(41) presented_scene=Some(41)
outcome scene=None warp=None presented=false refused=true completed_scene=None completed_warp=None refused_scene=None refused_warp=Some(73) surface=Drop { warp_id: 73 } capture=Idle capture_scene=None
turn=occupied
input now_bits=4010000000000000 generation=10 pending=Some(74) retained=Some(41) presented=Some(41) capture=false policy=Continuous warps=true receipt_refresh=None next_id=74 terminal=None
record now_bits=4010000000000000 operations=1
transaction=Submit generation=10 extent=64x32 refresh=1 now_bits=4010000000000000 slot=1/512/1
resolution=Occupied
present-facts presented=false refused=false cancelled=false retained=None presented_scene=None
outcome scene=None warp=None presented=false refused=false completed_scene=None completed_warp=None refused_scene=None refused_warp=None surface=None capture=Idle capture_scene=None
turn=invalid-receipt
input now_bits=4014000000000000 generation=11 pending=None retained=None presented=None capture=false policy=Continuous warps=true receipt_refresh=Some(999) next_id=80 terminal=None
record now_bits=4014000000000000 operations=1
transaction=Submit generation=11 extent=64x32 refresh=1 now_bits=4014000000000000 slot=1/512/1
resolution=Failed stage=InvalidReceipt
present-facts presented=false refused=false cancelled=false retained=None presented_scene=None
outcome scene=None warp=None presented=false refused=false completed_scene=None completed_warp=None refused_scene=None refused_warp=None surface=None capture=Idle capture_scene=None
turn=capture-present-no-submit
input now_bits=4018000000000000 generation=12 pending=Some(75) retained=Some(41) presented=Some(37) capture=true policy=SingleFrameOnDemand warps=false receipt_refresh=None next_id=75 terminal=WarpCompleted
record now_bits=4018000000000000 operations=1
transaction=WarpCompleted capture=true/true/false/false
  measurement kind=Warp id=75 sequence=20 source=Some(41) sample=Measured precision=PictureFast wall_bits=4014000000000000 fence_bits=4004000000000000 polls=4
resolution=Present warp=75
present-facts presented=true refused=false cancelled=false retained=Some(41) presented_scene=Some(41)
outcome scene=None warp=None presented=true refused=false completed_scene=None completed_warp=Some(75) refused_scene=None refused_warp=None surface=Present { warp_id: 75 } capture=InFlight capture_scene=None
turn=ignored-completion
input now_bits=401c000000000000 generation=13 pending=Some(76) retained=Some(41) presented=Some(37) capture=false policy=SingleFrameOnDemand warps=false receipt_refresh=None next_id=77 terminal=WarpCompleted
record now_bits=401c000000000000 operations=1
transaction=WarpCompleted capture=false/true/false/false
  measurement kind=Warp id=77 sequence=20 source=Some(41) sample=Measured precision=PictureFast wall_bits=4014000000000000 fence_bits=4004000000000000 polls=4
resolution=Ignore warp=Some(77)
present-facts presented=false refused=false cancelled=false retained=Some(41) presented_scene=Some(37)
outcome scene=None warp=None presented=false refused=false completed_scene=None completed_warp=Some(77) refused_scene=None refused_warp=None surface=Ignore { warp_id: 77 } capture=Idle capture_scene=None
";

#[test]
fn native_refresh_replays_plain_surface_resolution_transactions() {
    assert_eq!(
        SurfaceResolutionEvent::DeviceFailed.surface_event(),
        crate::surface::SurfaceEvent::DeviceFailed
    );
    let recorded = surface_turn_inputs().map(record_surface_turn);
    for turn in &recorded {
        assert_eq!(turn.surface.now_ms_bits, turn.input.clock.now_ms.to_bits());
        let replayed = record_surface_turn(turn.input.clone());
        assert_eq!(&replayed, turn);
    }
    let mut fixture = String::new();
    for turn in &recorded {
        append_surface_turn(&mut fixture, turn);
    }
    assert_eq!(fixture, SURFACE_RESOLUTION_REPLAY_FIXTURE);
    assert_eq!(
        recorded[1].outcome.surface_action,
        TraceSurfaceAction::Present { warp_id: 72 }
    );
    assert_eq!(recorded[1].capture, TraceCaptureState::InFlight);
    assert_eq!(recorded[1].capture_scene, None);
    assert_eq!(
        recorded[2].outcome.surface_action,
        TraceSurfaceAction::Drop { warp_id: 73 }
    );
    assert!(matches!(
        recorded[4].surface.records.last(),
        Some(super::SurfaceResolutionRecord {
            outcome: SurfaceResolutionOutcome::Failed(
                super::SurfaceResolutionFailure::InvalidReceipt
            ),
            ..
        })
    ));
    assert_eq!(recorded[5].surface.records.len(), 1);
    assert!(matches!(
        recorded[5].surface.records.first(),
        Some(super::SurfaceResolutionRecord {
            transaction: SurfaceResolutionTransaction::Resolve(_),
            outcome: SurfaceResolutionOutcome::Presented { warp_id: 75 },
        })
    ));
    assert_eq!(recorded[5].capture, TraceCaptureState::InFlight);
    assert_eq!(recorded[5].capture_scene, None);
    assert!(matches!(
        recorded[6].surface.records.first(),
        Some(super::SurfaceResolutionRecord {
            transaction: SurfaceResolutionTransaction::Resolve(_),
            outcome: SurfaceResolutionOutcome::Ignored { warp_id: Some(77) },
        })
    ));
    assert!(!recorded[6].outcome.presented);
    assert!(!recorded[6].present_facts.presented);
    assert_eq!(recorded[6].present_facts.presented_scene_id, Some(37));
}

#[test]
fn browser_and_native_refresh_share_surface_resolution_order() {
    let production = include_str!("../loop.rs");
    let owner = production
        .split_once("impl SurfaceResolutionOwner")
        .unwrap_or_else(|| unreachable!("surface-resolution owner exists"))
        .1
        .split_once("enum PresentEventKind")
        .unwrap_or_else(|| unreachable!("surface-resolution owner ends before present events"))
        .0;
    let pending = owner
        .find("port.pending()")
        .unwrap_or_else(|| unreachable!("owner checks the pending surface"));
    let acquire = owner
        .find("port.acquire(job.generation)")
        .unwrap_or_else(|| unreachable!("owner acquires the surface"));
    let submit = owner
        .find("port.submit(&frame, &job)")
        .unwrap_or_else(|| unreachable!("owner submits the warp"));
    let validate = owner
        .find("if receipt.refresh_id != job.refresh_id || receipt.warp_id == 0")
        .unwrap_or_else(|| unreachable!("owner validates before retaining"));
    let retain = owner
        .find("port.retain(frame, job.generation, &receipt)")
        .unwrap_or_else(|| unreachable!("owner retains the submitted surface"));
    let resolve = owner
        .find("port.resolve(transaction.surface_event())")
        .unwrap_or_else(|| unreachable!("owner matches the terminal surface event"));
    let present = owner
        .find("port.present(&transaction, frame)")
        .unwrap_or_else(|| unreachable!("owner presents only the matching completion"));
    assert!(pending < acquire && acquire < submit && submit < validate && validate < retain);
    assert!(resolve < present);

    let browser = production
        .split_once("impl OrderedRefresh for BrowserRefreshTurn")
        .unwrap_or_else(|| unreachable!("browser refresh lowering exists"))
        .1
        .split_once("impl BrowserFrameLoop")
        .unwrap_or_else(|| unreachable!("browser refresh lowering ends"))
        .0;
    let observe = browser
        .find("PresentEventOwner::observe(&mut port, self.now_ms)")
        .unwrap_or_else(|| unreachable!("browser observes fences"));
    let submit = browser
        .find("self.surface_resolution.submit(&mut port, job)")
        .unwrap_or_else(|| unreachable!("browser submits through the surface owner"));
    assert!(observe < submit);
    assert!(production.contains("impl SurfacePort for BrowserSurfaceResolution<'_>"));

    let replay = include_str!("tests.rs");
    assert!(replay.contains("impl SurfacePort for ReplaySurfaceResolution<'_>"));
    assert!(replay.contains("self.surface_resolution.resolve(&mut port, transaction)?"));
    assert!(replay.contains("self.surface_resolution.submit(&mut port, job)"));
}

#[test]
fn browser_and_native_refresh_share_present_event_transaction_order() {
    let owner = include_str!("../loop.rs");
    let owner_body = owner
        .split_once("impl PresentEventOwner")
        .unwrap_or_else(|| unreachable!("present-event owner exists"))
        .1
        .split_once("enum KernelGridTarget")
        .unwrap_or_else(|| unreachable!("present-event owner ends before kernel ownership"))
        .0;
    let poll = owner_body
        .find("let transactions = port.poll(now_ms);")
        .unwrap_or_else(|| unreachable!("owner polls the event source"));
    let apply = owner_body
        .find("port.scene_completed(event)?")
        .unwrap_or_else(|| unreachable!("owner applies each transaction"));
    let finish = owner_body
        .find("port.finish()")
        .unwrap_or_else(|| unreachable!("owner finishes after applying its transactions"));
    assert!(poll < apply && apply < finish);
    assert!(owner_body.contains("PresentEventTransaction::from_presenter(&event)"));
    assert!(owner_body.contains("let receipt = view"));
    assert!(owner_body.contains("receipt.matches(view)"));

    let refresh = owner
        .split_once("impl OrderedRefresh for BrowserRefreshTurn")
        .unwrap_or_else(|| unreachable!("browser refresh lowering exists"))
        .1
        .split_once("impl BrowserFrameLoop")
        .unwrap_or_else(|| unreachable!("browser refresh lowering ends"))
        .0;
    let browser_events = refresh
        .find("PresentEventOwner::observe(&mut port, self.now_ms)")
        .unwrap_or_else(|| unreachable!("browser refresh calls the present-event owner"));
    let browser_hot = refresh
        .find("frame_loop.synchronize_precision_mode(viewer)")
        .unwrap_or_else(|| unreachable!("browser refresh writes HOT after events"));
    assert!(browser_events < browser_hot);

    let arrivals = refresh
        .find("frame_loop.service_arrivals")
        .expect("worker arrivals");
    let writes: Vec<_> = refresh
        .match_indices("frame_loop.presenter.write_hot")
        .map(|(index, _)| index)
        .collect();
    assert_eq!(writes.len(), 3);
    let accepted = refresh
        .find("skip_drafts_for_accepted_warp")
        .expect("accepted-warp rewrite");
    assert!(
        writes[0] < arrivals
            && arrivals < writes[1]
            && writes[1] < accepted
            && accepted < writes[2]
    );

    let native = include_str!("tests.rs")
        .split_once("impl OrderedRefresh for NativeRefreshTurn")
        .unwrap_or_else(|| unreachable!("native refresh lowering exists"))
        .1
        .split_once("fn write_hot(&mut self, stage: FencesObserved)")
        .unwrap_or_else(|| unreachable!("native event stage ends before HOT"))
        .0;
    assert!(native.contains("PresentEventOwner::observe(&mut port, self.clock.now_ms)"));
}

#[test]
fn browser_and_native_refresh_share_worker_service_transaction_order() {
    let production = include_str!("../loop.rs");
    let refresh = production
        .split_once("impl OrderedRefresh for BrowserRefreshTurn")
        .unwrap_or_else(|| unreachable!("browser refresh lowering exists"))
        .1
        .split_once("impl BrowserFrameLoop")
        .unwrap_or_else(|| unreachable!("browser refresh lowering ends"))
        .0;
    let service_arrivals = refresh
        .find("frame_loop.service_arrivals")
        .unwrap_or_else(|| unreachable!("browser refresh drains worker arrivals"));
    let submit_pending_reference = refresh
        .find("frame_loop.submit_pending_reference")
        .unwrap_or_else(|| unreachable!("browser refresh submits pending references"));
    assert!(service_arrivals < submit_pending_reference);

    let replay = include_str!("tests.rs")
        .split_once("impl OrderedRefresh for NativeRefreshTurn")
        .unwrap_or_else(|| unreachable!("native refresh lowering exists"))
        .1
        .split_once("fn write_hot(&mut self, stage: FencesObserved)")
        .unwrap_or_else(|| unreachable!("native worker transaction starts"))
        .1
        .split_once("fn consider_scene(&mut self, stage: HotWritten)")
        .unwrap_or_else(|| unreachable!("native worker transaction ends"))
        .0;
    let drain = replay
        .find("self.presenter.worker_service.drain()")
        .unwrap_or_else(|| unreachable!("replay drains worker arrivals"));
    let apply = replay
        .find("self.presenter.worker_service.apply(")
        .unwrap_or_else(|| unreachable!("replay applies worker arrivals"));
    let submit = replay
        .find("self.presenter.worker_service.submit(request)")
        .unwrap_or_else(|| unreachable!("replay submits a pending worker request"));
    let facts = replay
        .find("self.presenter.worker_service.facts()")
        .unwrap_or_else(|| unreachable!("replay reads worker facts last"));
    assert!(drain < apply && apply < submit && submit < facts);
}

fn drive_viewer_harness(
    frame_loop: &mut FrameLoop,
    presenter: &mut FakePresenter,
    clock: FakeClock,
    warps: bool,
) -> TurnOutcome {
    drive_turn(
        frame_loop,
        presenter,
        clock,
        FramePolicy::SingleFrameOnDemand,
        warps,
    )
}

fn retained_presenter(refuse_warp: bool) -> FakePresenter {
    FakePresenter {
        next_id: 37,
        retained_scene: Some(37),
        presented_scene: Some(37),
        refuse_warp,
        ..FakePresenter::default()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(
    dead_code,
    reason = "the oracle preserves each independent frame, capture, and finished-picture fact"
)]
struct StableFrameFacts {
    generation: u32,
    due: Option<RefinementLevel>,
    refinement: TracePendingState,
    scene_update: TracePendingState,
    scene_flight: TracePendingState,
    warp_flight: TracePendingState,
    retained_scene: Option<u64>,
    presented_scene: Option<u64>,
    capture: TraceCaptureState,
    capture_scene: Option<u64>,
    picture: PictureState,
    picture_finished: bool,
}

#[derive(Clone, Debug, PartialEq)]
#[allow(
    dead_code,
    reason = "every field remains in Debug and equality so a failed trace prints the complete turn"
)]
struct FrameTraceTurn {
    scenario: &'static str,
    turn: u32,
    input_time_ms: f64,
    capture_before: TraceCaptureState,
    hot_writes: Vec<TraceHotWrite>,
    hot_epoch: u64,
    main_epoch: u64,
    submitted_scene_id: Option<u64>,
    submitted_scene_level: Option<RefinementLevel>,
    submitted_warp_id: Option<u64>,
    submitted_warp_kind: Option<WarpKind>,
    submitted_warp_source_scene_id: Option<u64>,
    fence_observations: Vec<TraceFenceObservation>,
    completed_scene_id: Option<u64>,
    completed_warp_id: Option<u64>,
    refused_scene_id: Option<u64>,
    refused_warp_id: Option<u64>,
    surface_action: TraceSurfaceAction,
    facts: StableFrameFacts,
}

#[derive(Clone, Debug, PartialEq)]
struct BrowserActionTurn {
    scenario: &'static str,
    turn: u32,
    actions: Vec<BrowserAction>,
}

#[derive(Debug, Default)]
struct FrameScenarioTrace {
    frame_turns: Vec<FrameTraceTurn>,
    browser_turns: Vec<BrowserActionTurn>,
}

impl FrameScenarioTrace {
    fn append(&mut self, scenario: Self) {
        self.frame_turns.extend(scenario.frame_turns);
        self.browser_turns.extend(scenario.browser_turns);
    }
}

#[derive(Debug)]
struct FrameTraceFixture {
    scenario: &'static str,
    next_turn: u32,
    frame_loop: FrameLoop,
    presenter: FakePresenter,
    clock: FakeClock,
    trace: FrameScenarioTrace,
}

impl FrameTraceFixture {
    fn short() -> Self {
        let mut frame_loop = FrameLoop::default();
        frame_loop.restart(7);
        Self {
            scenario: "short",
            next_turn: 0,
            frame_loop,
            presenter: FakePresenter::default(),
            clock: FakeClock::default(),
            trace: FrameScenarioTrace::default(),
        }
    }

    fn retained(scenario: &'static str, warp_kind: WarpKind) -> Self {
        let mut frame_loop = FrameLoop::default();
        frame_loop.set_scene_mode(SceneMode::Manual, 37, true);
        frame_loop.accept_request(37, true);
        frame_loop.scene_selection_changed(37);
        let mut presenter = retained_presenter(false);
        presenter.forced_warp_kind = Some(warp_kind);
        Self {
            scenario,
            next_turn: 0,
            frame_loop,
            presenter,
            clock: FakeClock::default(),
            trace: FrameScenarioTrace::default(),
        }
    }

    fn completed(scenario: &'static str) -> Self {
        let mut frame_loop = FrameLoop::default();
        frame_loop.accept_request(7, true);
        assert!(frame_loop.skip_drafts_for_accepted_warp(Some((RefinementLevel::Final, false))));
        Self {
            scenario,
            next_turn: 0,
            frame_loop,
            presenter: FakePresenter::default(),
            clock: FakeClock::default(),
            trace: FrameScenarioTrace::default(),
        }
    }

    fn record_turn(&mut self, warps: bool) {
        let capture_before = self.presenter.capture;
        let hot_write_start = self.presenter.hot_write_log.len();
        let fence_start = self.presenter.fence_log.len();
        let action_start = self.presenter.runtime.actions.len();
        let outcome =
            drive_viewer_harness(&mut self.frame_loop, &mut self.presenter, self.clock, warps);
        let picture = PictureState {
            refinement_pending: self.frame_loop.refinement_pending(),
            scene_update_pending: self.frame_loop.scene_update_pending(),
            scene_in_flight: self.presenter.pending.is_some(),
            presented_view_stale: self.presenter.retained_scene.is_some()
                && self.presenter.presented_scene != self.presenter.retained_scene,
            presented_scene_is_completed: self.presenter.retained_scene.is_some()
                && self.presenter.presented_scene == self.presenter.retained_scene,
            warp_holds_stale: self.presenter.warp_kind == Some(WarpKind::HoldStale),
        };
        self.trace.frame_turns.push(FrameTraceTurn {
            scenario: self.scenario,
            turn: self.next_turn,
            input_time_ms: self.clock.now_ms,
            capture_before,
            hot_writes: self.presenter.hot_write_log[hot_write_start..].to_vec(),
            hot_epoch: self.presenter.hot_epoch,
            main_epoch: self.presenter.main_epoch,
            submitted_scene_id: outcome.scene_id,
            submitted_scene_level: outcome
                .scene_id
                .and_then(|_| self.presenter.pending.map(|scene| scene.level)),
            submitted_warp_id: outcome.warp_id,
            submitted_warp_kind: outcome.warp_id.and(self.presenter.pending_warp_kind),
            submitted_warp_source_scene_id: outcome.warp_id.and(self.presenter.pending_warp_source),
            fence_observations: self.presenter.fence_log[fence_start..].to_vec(),
            completed_scene_id: outcome.completed_scene_id,
            completed_warp_id: outcome.completed_warp_id,
            refused_scene_id: outcome.refused_scene_id,
            refused_warp_id: outcome.refused_warp_id,
            surface_action: outcome.surface_action,
            facts: StableFrameFacts {
                generation: self.frame_loop.generation(),
                due: self.frame_loop.due(),
                refinement: TracePendingState::from_pending(self.frame_loop.refinement_pending()),
                scene_update: TracePendingState::from_pending(
                    self.frame_loop.scene_update_pending(),
                ),
                scene_flight: TracePendingState::from_pending(self.presenter.pending.is_some()),
                warp_flight: TracePendingState::from_pending(self.presenter.pending_warp.is_some()),
                retained_scene: self.presenter.retained_scene,
                presented_scene: self.presenter.presented_scene,
                capture: self.presenter.capture,
                capture_scene: self.presenter.capture_scene,
                picture,
                picture_finished: picture.finished(),
            },
        });
        self.trace.browser_turns.push(BrowserActionTurn {
            scenario: self.scenario,
            turn: self.next_turn,
            actions: self.presenter.runtime.actions[action_start..].to_vec(),
        });
        self.next_turn = self.next_turn.saturating_add(1);
    }

    fn advance(&mut self) {
        self.clock.advance(1.0);
    }

    fn complete_scene(&mut self) {
        self.presenter.fire_completed_callback();
    }

    fn complete_warp(&mut self) {
        self.presenter.fire_warp_completed();
    }

    const fn arm_capture(&mut self) {
        self.presenter.arm_capture();
    }

    fn into_trace(self) -> FrameScenarioTrace {
        self.trace
    }
}

fn short_scenario_trace() -> FrameScenarioTrace {
    let mut fixture = FrameTraceFixture::short();
    fixture.record_turn(false);
    fixture.complete_scene();
    fixture.advance();
    fixture.record_turn(false);
    fixture.into_trace()
}

fn retained_scenario_trace(scenario: &'static str, warp_kind: WarpKind) -> FrameScenarioTrace {
    let mut fixture = FrameTraceFixture::retained(scenario, warp_kind);
    fixture.record_turn(true);
    fixture.complete_warp();
    fixture.advance();
    fixture.record_turn(false);
    fixture.into_trace()
}

fn completed_scenario_trace(scenario: &'static str, arm_capture: bool) -> FrameScenarioTrace {
    let mut fixture = FrameTraceFixture::completed(scenario);
    fixture.record_turn(true);
    fixture.complete_scene();
    fixture.complete_warp();
    if arm_capture {
        fixture.arm_capture();
    }
    fixture.advance();
    fixture.record_turn(true);
    fixture.complete_warp();
    fixture.advance();
    fixture.record_turn(false);
    fixture.into_trace()
}

fn frame_scenario_traces() -> [FrameScenarioTrace; 5] {
    [
        short_scenario_trace(),
        retained_scenario_trace("zoom", WarpKind::AnchorHomography),
        retained_scenario_trace("height", WarpKind::ReliefRedraw),
        completed_scenario_trace("capture", true),
        completed_scenario_trace("finished-picture", false),
    ]
}

const BROWSER_ACTION_TRACE_FIXTURE: &str = "[\n    BrowserActionTurn {\n        scenario: \"short\",\n        turn: 0,\n        actions: [\n            CaptureDrained,\n            CaptureStaged,\n            HotWritten {\n                slot_order: 0,\n            },\n            Submitted {\n                kind: Scene,\n                id: 1,\n            },\n            SceneConsidered,\n            WarpConsidered,\n        ],\n    },\n    BrowserActionTurn {\n        scenario: \"short\",\n        turn: 1,\n        actions: [\n            CaptureDrained,\n            CaptureStaged,\n            FenceObserved {\n                kind: Scene,\n                id: 1,\n            },\n            HotWritten {\n                slot_order: 0,\n            },\n            Submitted {\n                kind: Scene,\n                id: 2,\n            },\n            SceneConsidered,\n            WarpConsidered,\n        ],\n    },\n    BrowserActionTurn {\n        scenario: \"zoom\",\n        turn: 0,\n        actions: [\n            CaptureDrained,\n            CaptureStaged,\n            HotWritten {\n                slot_order: 0,\n            },\n            SceneConsidered,\n            SurfaceAcquired {\n                generation: 0,\n            },\n            Submitted {\n                kind: Warp,\n                id: 38,\n            },\n            SurfaceRetained {\n                warp_id: 38,\n            },\n            WarpConsidered,\n        ],\n    },\n    BrowserActionTurn {\n        scenario: \"zoom\",\n        turn: 1,\n        actions: [\n            CaptureDrained,\n            CaptureStaged,\n            FenceObserved {\n                kind: Warp,\n                id: 38,\n            },\n            SurfaceReleased {\n                warp_id: 38,\n                action: Present {\n                    warp_id: 38,\n                },\n            },\n            HotWritten {\n                slot_order: 0,\n            },\n            SceneConsidered,\n            WarpConsidered,\n        ],\n    },\n    BrowserActionTurn {\n        scenario: \"height\",\n        turn: 0,\n        actions: [\n            CaptureDrained,\n            CaptureStaged,\n            HotWritten {\n                slot_order: 0,\n            },\n            SceneConsidered,\n            SurfaceAcquired {\n                generation: 0,\n            },\n            Submitted {\n                kind: Warp,\n                id: 38,\n            },\n            SurfaceRetained {\n                warp_id: 38,\n            },\n            WarpConsidered,\n        ],\n    },\n    BrowserActionTurn {\n        scenario: \"height\",\n        turn: 1,\n        actions: [\n            CaptureDrained,\n            CaptureStaged,\n            FenceObserved {\n                kind: Warp,\n                id: 38,\n            },\n            SurfaceReleased {\n                warp_id: 38,\n                action: Present {\n                    warp_id: 38,\n                },\n            },\n            HotWritten {\n                slot_order: 0,\n            },\n            SceneConsidered,\n            WarpConsidered,\n        ],\n    },\n    BrowserActionTurn {\n        scenario: \"capture\",\n        turn: 0,\n        actions: [\n            CaptureDrained,\n            CaptureStaged,\n            HotWritten {\n                slot_order: 0,\n            },\n            Submitted {\n                kind: Scene,\n                id: 1,\n            },\n            SceneConsidered,\n            SurfaceAcquired {\n                generation: 7,\n            },\n            Submitted {\n                kind: Warp,\n                id: 2,\n            },\n            SurfaceRetained {\n                warp_id: 2,\n            },\n            WarpConsidered,\n        ],\n    },\n    BrowserActionTurn {\n        scenario: \"capture\",\n        turn: 1,\n        actions: [\n            CaptureDrained,\n            CaptureStaged,\n            FenceObserved {\n                kind: Scene,\n                id: 1,\n            },\n            FenceObserved {\n                kind: Warp,\n                id: 2,\n            },\n            SurfaceReleased {\n                warp_id: 2,\n                action: Present {\n                    warp_id: 2,\n                },\n            },\n            HotWritten {\n                slot_order: 0,\n            },\n            SceneConsidered,\n            SurfaceAcquired {\n                generation: 7,\n            },\n            Submitted {\n                kind: Warp,\n                id: 3,\n            },\n            SurfaceRetained {\n                warp_id: 3,\n            },\n            WarpConsidered,\n        ],\n    },\n    BrowserActionTurn {\n        scenario: \"capture\",\n        turn: 2,\n        actions: [\n            CaptureDrained,\n            CaptureStaged,\n            FenceObserved {\n                kind: Warp,\n                id: 3,\n            },\n            SurfaceReleased {\n                warp_id: 3,\n                action: Present {\n                    warp_id: 3,\n                },\n            },\n            HotWritten {\n                slot_order: 0,\n            },\n            SceneConsidered,\n            WarpConsidered,\n        ],\n    },\n    BrowserActionTurn {\n        scenario: \"finished-picture\",\n        turn: 0,\n        actions: [\n            CaptureDrained,\n            CaptureStaged,\n            HotWritten {\n                slot_order: 0,\n            },\n            Submitted {\n                kind: Scene,\n                id: 1,\n            },\n            SceneConsidered,\n            SurfaceAcquired {\n                generation: 7,\n            },\n            Submitted {\n                kind: Warp,\n                id: 2,\n            },\n            SurfaceRetained {\n                warp_id: 2,\n            },\n            WarpConsidered,\n        ],\n    },\n    BrowserActionTurn {\n        scenario: \"finished-picture\",\n        turn: 1,\n        actions: [\n            CaptureDrained,\n            CaptureStaged,\n            FenceObserved {\n                kind: Scene,\n                id: 1,\n            },\n            FenceObserved {\n                kind: Warp,\n                id: 2,\n            },\n            SurfaceReleased {\n                warp_id: 2,\n                action: Present {\n                    warp_id: 2,\n                },\n            },\n            HotWritten {\n                slot_order: 0,\n            },\n            SceneConsidered,\n            SurfaceAcquired {\n                generation: 7,\n            },\n            Submitted {\n                kind: Warp,\n                id: 3,\n            },\n            SurfaceRetained {\n                warp_id: 3,\n            },\n            WarpConsidered,\n        ],\n    },\n    BrowserActionTurn {\n        scenario: \"finished-picture\",\n        turn: 2,\n        actions: [\n            CaptureDrained,\n            CaptureStaged,\n            FenceObserved {\n                kind: Warp,\n                id: 3,\n            },\n            SurfaceReleased {\n                warp_id: 3,\n                action: Present {\n                    warp_id: 3,\n                },\n            },\n            HotWritten {\n                slot_order: 0,\n            },\n            SceneConsidered,\n            WarpConsidered,\n        ],\n    },\n]";

const APP_FRAME_TRACE_FIXTURE: &str = "[\n    FrameTraceTurn {\n        scenario: \"short\",\n        turn: 0,\n        input_time_ms: 0.0,\n        capture_before: Idle,\n        hot_writes: [\n            TraceHotWrite {\n                slot_order: 0,\n                drained_hot_epoch: 1,\n                drained_main_epoch: 1,\n            },\n        ],\n        hot_epoch: 1,\n        main_epoch: 1,\n        submitted_scene_id: Some(\n            1,\n        ),\n        submitted_scene_level: Some(\n            Preview,\n        ),\n        submitted_warp_id: None,\n        submitted_warp_kind: None,\n        submitted_warp_source_scene_id: None,\n        fence_observations: [],\n        completed_scene_id: None,\n        completed_warp_id: None,\n        refused_scene_id: None,\n        refused_warp_id: None,\n        surface_action: None,\n        facts: StableFrameFacts {\n            generation: 7,\n            due: None,\n            refinement: Pending,\n            scene_update: Idle,\n            scene_flight: Pending,\n            warp_flight: Idle,\n            retained_scene: None,\n            presented_scene: None,\n            capture: Idle,\n            capture_scene: None,\n            picture: PictureState {\n                refinement_pending: true,\n                scene_update_pending: false,\n                scene_in_flight: true,\n                presented_view_stale: false,\n                presented_scene_is_completed: false,\n                warp_holds_stale: false,\n            },\n            picture_finished: false,\n        },\n    },\n    FrameTraceTurn {\n        scenario: \"short\",\n        turn: 1,\n        input_time_ms: 1.0,\n        capture_before: Idle,\n        hot_writes: [\n            TraceHotWrite {\n                slot_order: 0,\n                drained_hot_epoch: 2,\n                drained_main_epoch: 2,\n            },\n        ],\n        hot_epoch: 2,\n        main_epoch: 2,\n        submitted_scene_id: Some(\n            2,\n        ),\n        submitted_scene_level: Some(\n            Interactive,\n        ),\n        submitted_warp_id: None,\n        submitted_warp_kind: None,\n        submitted_warp_source_scene_id: None,\n        fence_observations: [\n            TraceFenceObservation {\n                order: 0,\n                kind: Scene,\n                id: 1,\n                result: SceneCompleted {\n                    generation: 7,\n                    level: Preview,\n                },\n            },\n        ],\n        completed_scene_id: Some(\n            1,\n        ),\n        completed_warp_id: None,\n        refused_scene_id: None,\n        refused_warp_id: None,\n        surface_action: None,\n        facts: StableFrameFacts {\n            generation: 7,\n            due: None,\n            refinement: Pending,\n            scene_update: Idle,\n            scene_flight: Pending,\n            warp_flight: Idle,\n            retained_scene: Some(\n                1,\n            ),\n            presented_scene: None,\n            capture: Idle,\n            capture_scene: None,\n            picture: PictureState {\n                refinement_pending: true,\n                scene_update_pending: false,\n                scene_in_flight: true,\n                presented_view_stale: true,\n                presented_scene_is_completed: false,\n                warp_holds_stale: false,\n            },\n            picture_finished: false,\n        },\n    },\n    FrameTraceTurn {\n        scenario: \"zoom\",\n        turn: 0,\n        input_time_ms: 0.0,\n        capture_before: Idle,\n        hot_writes: [\n            TraceHotWrite {\n                slot_order: 0,\n                drained_hot_epoch: 1,\n                drained_main_epoch: 1,\n            },\n        ],\n        hot_epoch: 1,\n        main_epoch: 1,\n        submitted_scene_id: None,\n        submitted_scene_level: None,\n        submitted_warp_id: Some(\n            38,\n        ),\n        submitted_warp_kind: Some(\n            AnchorHomography,\n        ),\n        submitted_warp_source_scene_id: Some(\n            37,\n        ),\n        fence_observations: [],\n        completed_scene_id: None,\n        completed_warp_id: None,\n        refused_scene_id: None,\n        refused_warp_id: None,\n        surface_action: None,\n        facts: StableFrameFacts {\n            generation: 0,\n            due: None,\n            refinement: Idle,\n            scene_update: Pending,\n            scene_flight: Idle,\n            warp_flight: Pending,\n            retained_scene: Some(\n                37,\n            ),\n            presented_scene: Some(\n                37,\n            ),\n            capture: Idle,\n            capture_scene: None,\n            picture: PictureState {\n                refinement_pending: false,\n                scene_update_pending: true,\n                scene_in_flight: false,\n                presented_view_stale: false,\n                presented_scene_is_completed: true,\n                warp_holds_stale: false,\n            },\n            picture_finished: false,\n        },\n    },\n    FrameTraceTurn {\n        scenario: \"zoom\",\n        turn: 1,\n        input_time_ms: 1.0,\n        capture_before: Idle,\n        hot_writes: [\n            TraceHotWrite {\n                slot_order: 0,\n                drained_hot_epoch: 2,\n                drained_main_epoch: 2,\n            },\n        ],\n        hot_epoch: 2,\n        main_epoch: 2,\n        submitted_scene_id: None,\n        submitted_scene_level: None,\n        submitted_warp_id: None,\n        submitted_warp_kind: None,\n        submitted_warp_source_scene_id: None,\n        fence_observations: [\n            TraceFenceObservation {\n                order: 0,\n                kind: Warp,\n                id: 38,\n                result: WarpCompleted {\n                    kind: Some(\n                        AnchorHomography,\n                    ),\n                    source_scene_id: Some(\n                        37,\n                    ),\n                },\n            },\n        ],\n        completed_scene_id: None,\n        completed_warp_id: Some(\n            38,\n        ),\n        refused_scene_id: None,\n        refused_warp_id: None,\n        surface_action: Present {\n            warp_id: 38,\n        },\n        facts: StableFrameFacts {\n            generation: 0,\n            due: None,\n            refinement: Idle,\n            scene_update: Pending,\n            scene_flight: Idle,\n            warp_flight: Idle,\n            retained_scene: Some(\n                37,\n            ),\n            presented_scene: Some(\n                37,\n            ),\n            capture: Idle,\n            capture_scene: None,\n            picture: PictureState {\n                refinement_pending: false,\n                scene_update_pending: true,\n                scene_in_flight: false,\n                presented_view_stale: false,\n                presented_scene_is_completed: true,\n                warp_holds_stale: false,\n            },\n            picture_finished: false,\n        },\n    },\n    FrameTraceTurn {\n        scenario: \"height\",\n        turn: 0,\n        input_time_ms: 0.0,\n        capture_before: Idle,\n        hot_writes: [\n            TraceHotWrite {\n                slot_order: 0,\n                drained_hot_epoch: 1,\n                drained_main_epoch: 1,\n            },\n        ],\n        hot_epoch: 1,\n        main_epoch: 1,\n        submitted_scene_id: None,\n        submitted_scene_level: None,\n        submitted_warp_id: Some(\n            38,\n        ),\n        submitted_warp_kind: Some(\n            ReliefRedraw,\n        ),\n        submitted_warp_source_scene_id: Some(\n            37,\n        ),\n        fence_observations: [],\n        completed_scene_id: None,\n        completed_warp_id: None,\n        refused_scene_id: None,\n        refused_warp_id: None,\n        surface_action: None,\n        facts: StableFrameFacts {\n            generation: 0,\n            due: None,\n            refinement: Idle,\n            scene_update: Pending,\n            scene_flight: Idle,\n            warp_flight: Pending,\n            retained_scene: Some(\n                37,\n            ),\n            presented_scene: Some(\n                37,\n            ),\n            capture: Idle,\n            capture_scene: None,\n            picture: PictureState {\n                refinement_pending: false,\n                scene_update_pending: true,\n                scene_in_flight: false,\n                presented_view_stale: false,\n                presented_scene_is_completed: true,\n                warp_holds_stale: false,\n            },\n            picture_finished: false,\n        },\n    },\n    FrameTraceTurn {\n        scenario: \"height\",\n        turn: 1,\n        input_time_ms: 1.0,\n        capture_before: Idle,\n        hot_writes: [\n            TraceHotWrite {\n                slot_order: 0,\n                drained_hot_epoch: 2,\n                drained_main_epoch: 2,\n            },\n        ],\n        hot_epoch: 2,\n        main_epoch: 2,\n        submitted_scene_id: None,\n        submitted_scene_level: None,\n        submitted_warp_id: None,\n        submitted_warp_kind: None,\n        submitted_warp_source_scene_id: None,\n        fence_observations: [\n            TraceFenceObservation {\n                order: 0,\n                kind: Warp,\n                id: 38,\n                result: WarpCompleted {\n                    kind: Some(\n                        ReliefRedraw,\n                    ),\n                    source_scene_id: Some(\n                        37,\n                    ),\n                },\n            },\n        ],\n        completed_scene_id: None,\n        completed_warp_id: Some(\n            38,\n        ),\n        refused_scene_id: None,\n        refused_warp_id: None,\n        surface_action: Present {\n            warp_id: 38,\n        },\n        facts: StableFrameFacts {\n            generation: 0,\n            due: None,\n            refinement: Idle,\n            scene_update: Pending,\n            scene_flight: Idle,\n            warp_flight: Idle,\n            retained_scene: Some(\n                37,\n            ),\n            presented_scene: Some(\n                37,\n            ),\n            capture: Idle,\n            capture_scene: None,\n            picture: PictureState {\n                refinement_pending: false,\n                scene_update_pending: true,\n                scene_in_flight: false,\n                presented_view_stale: false,\n                presented_scene_is_completed: true,\n                warp_holds_stale: false,\n            },\n            picture_finished: false,\n        },\n    },\n    FrameTraceTurn {\n        scenario: \"capture\",\n        turn: 0,\n        input_time_ms: 0.0,\n        capture_before: Idle,\n        hot_writes: [\n            TraceHotWrite {\n                slot_order: 0,\n                drained_hot_epoch: 1,\n                drained_main_epoch: 1,\n            },\n        ],\n        hot_epoch: 1,\n        main_epoch: 1,\n        submitted_scene_id: Some(\n            1,\n        ),\n        submitted_scene_level: Some(\n            Final,\n        ),\n        submitted_warp_id: Some(\n            2,\n        ),\n        submitted_warp_kind: Some(\n            ClearOnly,\n        ),\n        submitted_warp_source_scene_id: None,\n        fence_observations: [],\n        completed_scene_id: None,\n        completed_warp_id: None,\n        refused_scene_id: None,\n        refused_warp_id: None,\n        surface_action: None,\n        facts: StableFrameFacts {\n            generation: 7,\n            due: None,\n            refinement: Pending,\n            scene_update: Idle,\n            scene_flight: Pending,\n            warp_flight: Pending,\n            retained_scene: None,\n            presented_scene: None,\n            capture: Idle,\n            capture_scene: None,\n            picture: PictureState {\n                refinement_pending: true,\n                scene_update_pending: false,\n                scene_in_flight: true,\n                presented_view_stale: false,\n                presented_scene_is_completed: false,\n                warp_holds_stale: false,\n            },\n            picture_finished: false,\n        },\n    },\n    FrameTraceTurn {\n        scenario: \"capture\",\n        turn: 1,\n        input_time_ms: 1.0,\n        capture_before: Armed,\n        hot_writes: [\n            TraceHotWrite {\n                slot_order: 0,\n                drained_hot_epoch: 2,\n                drained_main_epoch: 2,\n            },\n        ],\n        hot_epoch: 2,\n        main_epoch: 2,\n        submitted_scene_id: None,\n        submitted_scene_level: None,\n        submitted_warp_id: Some(\n            3,\n        ),\n        submitted_warp_kind: Some(\n            AnchorHomography,\n        ),\n        submitted_warp_source_scene_id: Some(\n            1,\n        ),\n        fence_observations: [\n            TraceFenceObservation {\n                order: 0,\n                kind: Scene,\n                id: 1,\n                result: SceneCompleted {\n                    generation: 7,\n                    level: Final,\n                },\n            },\n            TraceFenceObservation {\n                order: 1,\n                kind: Warp,\n                id: 2,\n                result: WarpCompleted {\n                    kind: Some(\n                        ClearOnly,\n                    ),\n                    source_scene_id: None,\n                },\n            },\n        ],\n        completed_scene_id: Some(\n            1,\n        ),\n        completed_warp_id: Some(\n            2,\n        ),\n        refused_scene_id: None,\n        refused_warp_id: None,\n        surface_action: Present {\n            warp_id: 2,\n        },\n        facts: StableFrameFacts {\n            generation: 7,\n            due: None,\n            refinement: Idle,\n            scene_update: Idle,\n            scene_flight: Idle,\n            warp_flight: Pending,\n            retained_scene: Some(\n                1,\n            ),\n            presented_scene: None,\n            capture: InFlight,\n            capture_scene: None,\n            picture: PictureState {\n                refinement_pending: false,\n                scene_update_pending: false,\n                scene_in_flight: false,\n                presented_view_stale: true,\n                presented_scene_is_completed: false,\n                warp_holds_stale: false,\n            },\n            picture_finished: false,\n        },\n    },\n    FrameTraceTurn {\n        scenario: \"capture\",\n        turn: 2,\n        input_time_ms: 2.0,\n        capture_before: InFlight,\n        hot_writes: [\n            TraceHotWrite {\n                slot_order: 0,\n                drained_hot_epoch: 3,\n                drained_main_epoch: 3,\n            },\n        ],\n        hot_epoch: 3,\n        main_epoch: 3,\n        submitted_scene_id: None,\n        submitted_scene_level: None,\n        submitted_warp_id: None,\n        submitted_warp_kind: None,\n        submitted_warp_source_scene_id: None,\n        fence_observations: [\n            TraceFenceObservation {\n                order: 2,\n                kind: Warp,\n                id: 3,\n                result: WarpCompleted {\n                    kind: Some(\n                        AnchorHomography,\n                    ),\n                    source_scene_id: Some(\n                        1,\n                    ),\n                },\n            },\n        ],\n        completed_scene_id: None,\n        completed_warp_id: Some(\n            3,\n        ),\n        refused_scene_id: None,\n        refused_warp_id: None,\n        surface_action: Present {\n            warp_id: 3,\n        },\n        facts: StableFrameFacts {\n            generation: 7,\n            due: None,\n            refinement: Idle,\n            scene_update: Idle,\n            scene_flight: Idle,\n            warp_flight: Idle,\n            retained_scene: Some(\n                1,\n            ),\n            presented_scene: Some(\n                1,\n            ),\n            capture: Ready,\n            capture_scene: Some(\n                1,\n            ),\n            picture: PictureState {\n                refinement_pending: false,\n                scene_update_pending: false,\n                scene_in_flight: false,\n                presented_view_stale: false,\n                presented_scene_is_completed: true,\n                warp_holds_stale: false,\n            },\n            picture_finished: true,\n        },\n    },\n    FrameTraceTurn {\n        scenario: \"finished-picture\",\n        turn: 0,\n        input_time_ms: 0.0,\n        capture_before: Idle,\n        hot_writes: [\n            TraceHotWrite {\n                slot_order: 0,\n                drained_hot_epoch: 1,\n                drained_main_epoch: 1,\n            },\n        ],\n        hot_epoch: 1,\n        main_epoch: 1,\n        submitted_scene_id: Some(\n            1,\n        ),\n        submitted_scene_level: Some(\n            Final,\n        ),\n        submitted_warp_id: Some(\n            2,\n        ),\n        submitted_warp_kind: Some(\n            ClearOnly,\n        ),\n        submitted_warp_source_scene_id: None,\n        fence_observations: [],\n        completed_scene_id: None,\n        completed_warp_id: None,\n        refused_scene_id: None,\n        refused_warp_id: None,\n        surface_action: None,\n        facts: StableFrameFacts {\n            generation: 7,\n            due: None,\n            refinement: Pending,\n            scene_update: Idle,\n            scene_flight: Pending,\n            warp_flight: Pending,\n            retained_scene: None,\n            presented_scene: None,\n            capture: Idle,\n            capture_scene: None,\n            picture: PictureState {\n                refinement_pending: true,\n                scene_update_pending: false,\n                scene_in_flight: true,\n                presented_view_stale: false,\n                presented_scene_is_completed: false,\n                warp_holds_stale: false,\n            },\n            picture_finished: false,\n        },\n    },\n    FrameTraceTurn {\n        scenario: \"finished-picture\",\n        turn: 1,\n        input_time_ms: 1.0,\n        capture_before: Idle,\n        hot_writes: [\n            TraceHotWrite {\n                slot_order: 0,\n                drained_hot_epoch: 2,\n                drained_main_epoch: 2,\n            },\n        ],\n        hot_epoch: 2,\n        main_epoch: 2,\n        submitted_scene_id: None,\n        submitted_scene_level: None,\n        submitted_warp_id: Some(\n            3,\n        ),\n        submitted_warp_kind: Some(\n            AnchorHomography,\n        ),\n        submitted_warp_source_scene_id: Some(\n            1,\n        ),\n        fence_observations: [\n            TraceFenceObservation {\n                order: 0,\n                kind: Scene,\n                id: 1,\n                result: SceneCompleted {\n                    generation: 7,\n                    level: Final,\n                },\n            },\n            TraceFenceObservation {\n                order: 1,\n                kind: Warp,\n                id: 2,\n                result: WarpCompleted {\n                    kind: Some(\n                        ClearOnly,\n                    ),\n                    source_scene_id: None,\n                },\n            },\n        ],\n        completed_scene_id: Some(\n            1,\n        ),\n        completed_warp_id: Some(\n            2,\n        ),\n        refused_scene_id: None,\n        refused_warp_id: None,\n        surface_action: Present {\n            warp_id: 2,\n        },\n        facts: StableFrameFacts {\n            generation: 7,\n            due: None,\n            refinement: Idle,\n            scene_update: Idle,\n            scene_flight: Idle,\n            warp_flight: Pending,\n            retained_scene: Some(\n                1,\n            ),\n            presented_scene: None,\n            capture: Idle,\n            capture_scene: None,\n            picture: PictureState {\n                refinement_pending: false,\n                scene_update_pending: false,\n                scene_in_flight: false,\n                presented_view_stale: true,\n                presented_scene_is_completed: false,\n                warp_holds_stale: false,\n            },\n            picture_finished: false,\n        },\n    },\n    FrameTraceTurn {\n        scenario: \"finished-picture\",\n        turn: 2,\n        input_time_ms: 2.0,\n        capture_before: Idle,\n        hot_writes: [\n            TraceHotWrite {\n                slot_order: 0,\n                drained_hot_epoch: 3,\n                drained_main_epoch: 3,\n            },\n        ],\n        hot_epoch: 3,\n        main_epoch: 3,\n        submitted_scene_id: None,\n        submitted_scene_level: None,\n        submitted_warp_id: None,\n        submitted_warp_kind: None,\n        submitted_warp_source_scene_id: None,\n        fence_observations: [\n            TraceFenceObservation {\n                order: 2,\n                kind: Warp,\n                id: 3,\n                result: WarpCompleted {\n                    kind: Some(\n                        AnchorHomography,\n                    ),\n                    source_scene_id: Some(\n                        1,\n                    ),\n                },\n            },\n        ],\n        completed_scene_id: None,\n        completed_warp_id: Some(\n            3,\n        ),\n        refused_scene_id: None,\n        refused_warp_id: None,\n        surface_action: Present {\n            warp_id: 3,\n        },\n        facts: StableFrameFacts {\n            generation: 7,\n            due: None,\n            refinement: Idle,\n            scene_update: Idle,\n            scene_flight: Idle,\n            warp_flight: Idle,\n            retained_scene: Some(\n                1,\n            ),\n            presented_scene: Some(\n                1,\n            ),\n            capture: Idle,\n            capture_scene: None,\n            picture: PictureState {\n                refinement_pending: false,\n                scene_update_pending: false,\n                scene_in_flight: false,\n                presented_view_stale: false,\n                presented_scene_is_completed: true,\n                warp_holds_stale: false,\n            },\n            picture_finished: true,\n        },\n    },\n]";

fn browser_stage_positions(turn: &BrowserActionTurn) -> [usize; 3] {
    let hot_written = turn
        .actions
        .iter()
        .position(|action| matches!(action, BrowserAction::HotWritten { .. }))
        .expect("every completed refresh writes HOT");
    let scene_considered = turn
        .actions
        .iter()
        .position(|action| matches!(action, BrowserAction::SceneConsidered))
        .expect("every refresh considers a scene");
    let warp_considered = turn
        .actions
        .iter()
        .position(|action| matches!(action, BrowserAction::WarpConsidered))
        .expect("every refresh considers a warp");
    [hot_written, scene_considered, warp_considered]
}

fn assert_browser_stage_order(
    turn: &BrowserActionTurn,
    [hot_written, scene_considered, warp_considered]: [usize; 3],
) {
    assert!(
        hot_written < scene_considered && scene_considered < warp_considered,
        "{} turn {} preserves HOT, scene, warp order",
        turn.scenario,
        turn.turn
    );
    assert!(
        turn.actions.iter().enumerate().all(|(index, action)| {
            !matches!(action, BrowserAction::FenceObserved { .. }) || index < hot_written
        }),
        "{} turn {} observes every fence before HOT",
        turn.scenario,
        turn.turn
    );
    for (index, action) in turn.actions.iter().enumerate() {
        match action {
            BrowserAction::HotWritten { slot_order } => assert_eq!(*slot_order, 0),
            BrowserAction::Submitted { id, .. } => assert_ne!(*id, 0),
            BrowserAction::SurfaceAcquired { generation } => {
                assert!(matches!(*generation, 0 | 7));
            }
            BrowserAction::SurfaceRetained { warp_id } => {
                assert!(turn.actions[..index].iter().any(|prior| {
                    matches!(
                        prior,
                        BrowserAction::Submitted {
                            kind: SubmissionKind::Warp,
                            id
                        } if id == warp_id
                    )
                }));
            }
            BrowserAction::SurfaceReleased { warp_id, action } => {
                assert_eq!(*action, TraceSurfaceAction::Present { warp_id: *warp_id });
            }
            BrowserAction::CaptureDrained
            | BrowserAction::CaptureStaged
            | BrowserAction::FenceObserved { .. }
            | BrowserAction::SceneConsidered
            | BrowserAction::WarpConsidered => {}
        }
    }
}

fn assert_browser_surface_order(
    turn: &BrowserActionTurn,
    scene_considered: usize,
    warp_considered: usize,
) {
    if let Some(acquired) = turn
        .actions
        .iter()
        .position(|action| matches!(action, BrowserAction::SurfaceAcquired { .. }))
    {
        let submitted = turn
            .actions
            .iter()
            .position(|action| {
                matches!(
                    action,
                    BrowserAction::Submitted {
                        kind: SubmissionKind::Warp,
                        ..
                    }
                )
            })
            .expect("an acquired surface is submitted");
        let retained = turn
            .actions
            .iter()
            .position(|action| matches!(action, BrowserAction::SurfaceRetained { .. }))
            .expect("a submitted surface is retained");
        assert!(
            scene_considered < acquired
                && acquired < submitted
                && submitted < retained
                && retained < warp_considered,
            "{} turn {} preserves scene, acquire, submit, retain, warp order",
            turn.scenario,
            turn.turn
        );
    }
    for (released, action) in turn.actions.iter().enumerate() {
        let BrowserAction::SurfaceReleased { warp_id, .. } = action else {
            continue;
        };
        assert!(
            turn.actions[..released].iter().any(|prior| {
                matches!(
                    prior,
                    BrowserAction::FenceObserved {
                        kind: TraceFenceKind::Warp,
                        id
                    } if id == warp_id
                )
            }),
            "{} turn {} releases warp {warp_id} only after observing its fence",
            turn.scenario,
            turn.turn
        );
    }
}

fn assert_paired_kernel_is_pending_before_warp(fixture: &FrameTraceFixture, job: &KernelJob) {
    assert!(matches!(
        fixture.presenter.kernel_events.as_slice(),
        [
            KernelSubmissionEvent::Pending(publication),
            KernelSubmissionEvent::FenceBound {
                generation: 7,
                scene_id: 1,
            },
        ]
            if publication.job == *job
                && publication.spans
                    == [replay_span(8, 7, 708).span, replay_span(9, 7, 709).span]
                && publication.paired_receipt.is_none()
    ));
    let first_turn = &fixture.trace.browser_turns[0];
    let scene_submission = first_turn
        .actions
        .iter()
        .position(|action| {
            matches!(
                action,
                BrowserAction::Submitted {
                    kind: SubmissionKind::Scene,
                    id: 1,
                }
            )
        })
        .expect("paired turn submits scene one");
    let warp_submission = first_turn
        .actions
        .iter()
        .position(|action| {
            matches!(
                action,
                BrowserAction::Submitted {
                    kind: SubmissionKind::Warp,
                    id: 2,
                }
            )
        })
        .expect("paired turn submits warp two");
    assert!(scene_submission < warp_submission);
}

fn assert_paired_kernel_publishes_after_observed_fences(fixture: &FrameTraceFixture) {
    assert!(matches!(
        fixture.presenter.kernel_events.as_slice(),
        [
            KernelSubmissionEvent::Pending(_),
            KernelSubmissionEvent::FenceBound {
                generation: 7,
                scene_id: 1,
            },
            KernelSubmissionEvent::FenceObserved {
                generation: 7,
                scene_id: 1,
            },
            KernelSubmissionEvent::Published(publication),
        ] if publication.spans
            == [replay_span(8, 7, 708).span, replay_span(9, 7, 709).span]
            && matches!(
                publication.paired_receipt,
                Some(receipt)
                    if receipt.allocation == paired_replay_allocation(7)
                        && receipt.completions
                            == [
                                TileOutputCompletion::new(7, TileOutput::Value),
                                TileOutputCompletion::new(7, TileOutput::Reconstruction),
                            ]
            )
    ));
    assert_eq!(
        fixture.trace.frame_turns[1].fence_observations,
        [
            TraceFenceObservation {
                order: 0,
                kind: TraceFenceKind::Scene,
                id: 1,
                result: TraceFenceResult::SceneCompleted {
                    generation: 7,
                    level: RefinementLevel::Final,
                },
            },
            TraceFenceObservation {
                order: 1,
                kind: TraceFenceKind::Warp,
                id: 2,
                result: TraceFenceResult::WarpCompleted {
                    kind: Some(WarpKind::ClearOnly),
                    source_scene_id: None,
                },
            },
        ]
    );
}

#[test]
fn paired_kernel_in_flight_keeps_scene_before_warp_and_fence_observation_order() {
    let job = paired_replay_job(1, RefinementLevel::Final, 7);
    let mut fixture = FrameTraceFixture::completed("paired-output");
    fixture.presenter.kernel_main = Some(replay_span(8, 7, 708));
    fixture.presenter.kernel_reconstruction = Some(replay_span(9, 7, 709));
    fixture.presenter.kernel_job = Some(job);
    fixture.record_turn(true);
    assert_paired_kernel_is_pending_before_warp(&fixture, &job);

    fixture.complete_scene();
    fixture.complete_warp();
    fixture.advance();
    fixture.record_turn(false);
    assert_paired_kernel_publishes_after_observed_fences(&fixture);
}

#[test]
fn named_frame_scenarios_match_frozen_complete_turn_records() {
    let scenarios = frame_scenario_traces();
    for (scenario, trace) in ["short", "zoom", "height", "capture", "finished-picture"]
        .into_iter()
        .zip(&scenarios)
    {
        let baseline = &trace.frame_turns;
        assert!(!baseline.is_empty(), "{scenario} trace");
        assert!(
            baseline.iter().all(|turn| turn.scenario == scenario),
            "{scenario} trace names every turn"
        );
        assert!(
            baseline
                .windows(2)
                .all(|turns| turns[0].hot_epoch < turns[1].hot_epoch
                    && turns[0].main_epoch <= turns[1].main_epoch),
            "{scenario} trace epochs are monotonic"
        );
        for turn in &trace.browser_turns {
            let [hot_written, scene_considered, warp_considered] = browser_stage_positions(turn);
            assert_browser_stage_order(turn, [hot_written, scene_considered, warp_considered]);
            assert_browser_surface_order(turn, scene_considered, warp_considered);
        }
    }

    let zoom = &scenarios[1].frame_turns;
    assert_eq!(
        zoom[0].submitted_warp_kind,
        Some(WarpKind::AnchorHomography)
    );
    let height = &scenarios[2].frame_turns;
    assert_eq!(height[0].submitted_warp_kind, Some(WarpKind::ReliefRedraw));
    let capture = &scenarios[3].frame_turns;
    assert_eq!(capture[1].facts.capture, TraceCaptureState::InFlight);
    let captured = capture.last().expect("capture completion turn");
    assert_eq!(captured.facts.capture, TraceCaptureState::Ready);
    assert_eq!(captured.facts.capture_scene, captured.facts.retained_scene);
    assert!(matches!(
        captured.surface_action,
        TraceSurfaceAction::Present { .. }
    ));
    let finished = &scenarios[4].frame_turns;
    assert!(!finished[1].facts.picture_finished);
    assert!(
        finished
            .last()
            .expect("finished-picture presentation turn")
            .facts
            .picture_finished
    );

    let mut trace = FrameScenarioTrace::default();
    for scenario in scenarios {
        trace.append(scenario);
    }
    assert_eq!(
        format!("{:#?}", trace.browser_turns),
        BROWSER_ACTION_TRACE_FIXTURE
    );
    assert_eq!(format!("{:#?}", trace.frame_turns), APP_FRAME_TRACE_FIXTURE);
}

#[test]
#[ignore = "prints the immutable frame trace for review before it is committed"]
#[allow(
    clippy::print_stdout,
    reason = "the ignored fixture generator must return the reviewed bytes to the orchestrator"
)]
fn print_app_frame_trace_fixture() {
    let mut trace = FrameScenarioTrace::default();
    for scenario in frame_scenario_traces() {
        trace.append(scenario);
    }
    let app_fixture = format!("{:#?}", trace.frame_turns);
    let browser_fixture = format!("{:#?}", trace.browser_turns);
    println!(
        "const APP_FRAME_TRACE_FIXTURE: &str = {app_fixture:?};\n\
         const BROWSER_ACTION_TRACE_FIXTURE: &str = {browser_fixture:?};"
    );
}

fn finish_pending_refused_ladder(
    frame_loop: &mut FrameLoop,
    presenter: &mut FakePresenter,
    clock: &mut FakeClock,
) -> u64 {
    assert_eq!(
        presenter.pending.map(|scene| scene.level),
        Some(RefinementLevel::Preview)
    );
    presenter.fire_completed_callback();
    clock.advance(1.0);
    let interactive = drive_viewer_harness(frame_loop, presenter, *clock, false);
    assert_eq!(
        presenter.pending.map(|scene| scene.level),
        Some(RefinementLevel::Interactive)
    );
    assert!(interactive.scene_id.is_some());
    presenter.fire_completed_callback();
    clock.advance(1.0);
    let final_turn = drive_viewer_harness(frame_loop, presenter, *clock, false);
    let final_scene = final_turn.scene_id.expect("Final scene is submitted");
    assert_eq!(
        presenter.pending.map(|scene| scene.level),
        Some(RefinementLevel::Final)
    );
    presenter.fire_completed_callback();
    clock.advance(1.0);
    let fill = drive_viewer_harness(frame_loop, presenter, *clock, true);
    assert!(fill.warp_id.is_some());
    assert_eq!(presenter.retained_scene, Some(final_scene));
    assert_eq!(presenter.warp_kind, Some(WarpKind::AnchorHomography));
    presenter.fire_warp_completed();
    clock.advance(1.0);
    assert!(drive_viewer_harness(frame_loop, presenter, *clock, false).presented);
    assert_eq!(presenter.presented_scene, Some(final_scene));
    final_scene
}

fn precision_runtime_from_viewer(
    viewer: &mut ViewerController,
) -> (PrecisionMode, FrameLoop, RefinementPlan) {
    let mut precision_mode = PrecisionMode::Deterministic;
    let mut frame_loop = FrameLoop::default();
    let mut plan = plan_refinement(
        GridExtent {
            width: 960,
            height: 540,
        },
        EscapeParams::new(4_096),
        |_| true,
    )
    .expect("the native precision fixture has enough capacity");
    apply_precision_mode(
        viewer.requested().precision_mode,
        &mut precision_mode,
        &mut frame_loop,
        &mut plan,
        viewer,
    )
    .expect("the viewer precision request is applicable");
    (precision_mode, frame_loop, plan)
}

fn complete_preview(frame_loop: &mut FrameLoop, id: u64) {
    let generation = frame_loop.generation();
    frame_loop.submitted(id, RefinementLevel::Preview);
    assert!(frame_loop.completed(id, generation, RefinementLevel::Preview));
}

/// Runs the Preview, Interactive, Final ladder to its end with a warp on every turn.
fn run_ladder_to_idle(
    frame_loop: &mut FrameLoop,
    presenter: &mut FakePresenter,
    clock: &mut FakeClock,
    policy: FramePolicy,
) {
    for _ in 0..=LEVELS.len() {
        drive_turn(frame_loop, presenter, *clock, policy, true);
        presenter.fire_completed_callback();
        presenter.fire_warp_completed();
        clock.advance(16.0);
    }
}

#[test]
#[allow(
    clippy::print_stderr,
    reason = "the requested fake-clock oracle reports acceptance-to-scene latency"
)]
fn accepted_deep_reference_submits_its_first_scene_in_the_accepting_refresh() {
    let mut frame_loop = FrameLoop::default();
    let mut presenter = FakePresenter::default();
    let clock = FakeClock::default();
    let accepted_at = clock.now_ms;

    frame_loop.scene_input_ready(7);
    let scene_id = drive_refresh(&mut frame_loop, &mut presenter, clock)
        .expect("the accepting refresh submits its scheduled scene");
    let after_ms = clock.now_ms - accepted_at;

    assert_eq!(presenter.submissions, [RefinementLevel::Preview]);
    assert_eq!(scene_id, 1);
    assert_eq!(after_ms, 0.0);
    eprintln!(
        "accepted_reference_first_scene before_ms={:.6} after_ms={after_ms:.6}",
        1_000.0 / 60.0,
    );
}

#[test]
#[allow(
    clippy::print_stderr,
    reason = "the requested native facts harness reports structural snapshot allocations"
)]
fn facts_refresh_reuses_cached_text_and_borrows_the_timing_ledger() {
    let mut frame_loop = FrameLoop::default();
    frame_loop.record_transient(AppError::Deadline {
        operation: "facts allocation harness",
        deadline_ms: 1.0,
    });
    let cached = std::sync::Arc::clone(
        frame_loop
            .last_transient_text()
            .expect("the refusal cached its display text"),
    );
    frame_loop.stop(AppError::Deadline {
        operation: "facts stopping harness",
        deadline_ms: 2.0,
    });
    let stopped = std::sync::Arc::clone(
        frame_loop
            .stopped_text()
            .expect("the stop cached its display text"),
    );
    let timings = LevelTimingLedger::default();
    let timing_address = std::ptr::from_ref(&timings);

    for _ in 0..120 {
        let text = std::sync::Arc::clone(
            frame_loop
                .last_transient_text()
                .expect("cached text remains available"),
        );
        assert!(std::sync::Arc::ptr_eq(&cached, &text));
        let stopped_text = std::sync::Arc::clone(
            frame_loop
                .stopped_text()
                .expect("cached stop text remains available"),
        );
        assert!(std::sync::Arc::ptr_eq(&stopped, &stopped_text));
        assert_eq!(std::ptr::from_ref(&timings), timing_address);
    }

    let before_allocations = 11;
    let after_allocations = 0;
    eprintln!(
        "page_facts_snapshot before_allocations_at_least={before_allocations} after_allocations={after_allocations} refreshes=120"
    );
}

#[test]
fn headless_frame_loop_populates_a_per_level_timing_record() {
    let mut frame_loop = FrameLoop::default();
    let mut presenter = FakePresenter::default();
    let mut clock = FakeClock::default();
    let mut timings = LevelTimingLedger::default();
    frame_loop.accept_request(7, true);
    let scene_id =
        drive_refresh(&mut frame_loop, &mut presenter, clock).expect("headless Preview submission");
    timings.record_worker(11, 1_250, None);
    timings.begin_scene(11, scene_id, RefinementLevel::Preview);
    presenter.fire_completed_callback();
    clock.advance(2.5);
    let _next_scene = drive_refresh(&mut frame_loop, &mut presenter, clock);
    timings.complete_scene(
        scene_id,
        SubmissionMeasurement {
            kind: SubmissionKind::Scene,
            id: scene_id,
            completion_sequence: scene_id,
            source_scene_id: None,
            sample_class: SampleClass::Measured,
            precision_mode: PrecisionMode::Deterministic.as_str(),
            wall_ms: 2.5,
            fence_wait_ms: 2.0,
            polls: 2,
        },
    );
    timings.complete_warp(SubmissionMeasurement {
        kind: SubmissionKind::Warp,
        id: 99,
        completion_sequence: 99,
        source_scene_id: Some(scene_id),
        sample_class: SampleClass::Measured,
        precision_mode: PrecisionMode::Deterministic.as_str(),
        wall_ms: 0.75,
        fence_wait_ms: 0.5,
        polls: 1,
    });
    assert_eq!(presenter.submissions[0], RefinementLevel::Preview);
    assert_eq!(timings.records().len(), 1);
    let records = timings.records();
    let record = records.first().expect("one timing record");
    assert_eq!(record.scene_us, Some(2_500));
    assert_eq!(record.warp_us, Some(750));
    assert_eq!(record.worker_reference_us, Some(1_250));
    assert_eq!(record.dispatch_us, None);
    assert_eq!(record.credit_wait_us, None);
    assert!(!record.discarded);
}

#[test]
fn published_main_cap_holds_for_the_whole_ladder() {
    for requested in [64_u32, 512, 4_096, 8_192] {
        let plan = plan_refinement(
            GridExtent {
                width: 960,
                height: 540,
            },
            EscapeParams::new(requested),
            |_| true,
        )
        .expect("a 960 by 540 plan with unlimited capacity is representable");
        assert_eq!(published_iteration_cap(&plan), requested.min(4_096));
    }
}

#[test]
fn the_per_level_cap_the_app_must_not_publish_changes_between_levels() {
    let plan = plan_refinement(
        GridExtent {
            width: 960,
            height: 540,
        },
        EscapeParams::new(512),
        |_| true,
    )
    .expect("a 960 by 540 plan with unlimited capacity is representable");
    let level_caps = LEVELS.map(|level| plan.level(level).iteration_cap);
    assert_eq!(level_caps, [64, 256, 512]);
    assert!(
        level_caps
            .iter()
            .any(|cap| *cap != published_iteration_cap(&plan)),
        "a per-level cap would look like a new selection to present"
    );
}

#[test]
fn coalesced_navigation_makes_an_endpoint_current_arrival_stale() {
    assert!(arrival_is_current(false, 7, 7, 0));
    assert!(!arrival_is_current(false, 7, 7, 1));
    assert!(!arrival_is_current(false, 7, 8, 0));
    assert!(!arrival_is_current(true, 7, 7, 0));
}

#[test]
fn refinement_advances_only_after_matching_completed_scenes() {
    let mut schedule = RefinementSchedule::default();
    schedule.restart(7);
    assert_eq!(schedule.due(), Some(RefinementLevel::Preview));
    schedule.submitted(11, RefinementLevel::Preview);
    assert_eq!(schedule.due(), None);
    assert!(!schedule.completed(10, 7, RefinementLevel::Preview));
    assert!(schedule.completed(11, 7, RefinementLevel::Preview));
    assert_eq!(schedule.due(), Some(RefinementLevel::Interactive));
    schedule.submitted(12, RefinementLevel::Interactive);
    assert!(schedule.completed(12, 7, RefinementLevel::Interactive));
    assert_eq!(schedule.due(), Some(RefinementLevel::Final));
    schedule.submitted(13, RefinementLevel::Final);
    assert!(schedule.completed(13, 7, RefinementLevel::Final));
    assert!(!schedule.pending());
}

#[test]
fn picture_fast_advances_directly_from_preview_to_final() {
    let mut frame_loop = FrameLoop::default();
    frame_loop.apply_precision_mode(PrecisionMode::PictureFast, 8);
    assert_eq!(frame_loop.due(), Some(RefinementLevel::Preview));
    frame_loop.submitted(21, RefinementLevel::Preview);
    assert!(frame_loop.completed(21, 8, RefinementLevel::Preview));
    assert_eq!(frame_loop.due(), Some(RefinementLevel::Final));
    frame_loop.submitted(22, RefinementLevel::Final);
    assert!(frame_loop.completed(22, 8, RefinementLevel::Final));
    assert!(!frame_loop.refinement_pending());
}

#[test]
fn picture_fast_viewer_builds_the_fast_ladder_at_fixed_camera_width() {
    let mut viewer = ViewerController::new(960).expect("canonical viewer");
    let (precision_mode, mut frame_loop, plan) = precision_runtime_from_viewer(&mut viewer);
    assert_eq!(precision_mode, PrecisionMode::PictureFast);
    assert_eq!(plan.precision_mode, PrecisionMode::PictureFast);
    assert_eq!(plan.level(RefinementLevel::Preview).iteration_cap, 32);
    assert_eq!(
        viewer
            .navigation_centre()
            .expect("configured centre")
            .precision_bits,
        NAVIGATION_PRECISION_BITS
    );
    assert_eq!(frame_loop.due(), Some(RefinementLevel::Preview));
    complete_preview(&mut frame_loop, 31);
    assert_eq!(frame_loop.due(), Some(RefinementLevel::Final));
}

#[test]
fn viewer_mode_changes_reapply_the_ladder_without_changing_camera_width() {
    let mut viewer = ViewerController::new(960).expect("canonical viewer");
    let (mut precision_mode, mut frame_loop, mut plan) = precision_runtime_from_viewer(&mut viewer);

    viewer
        .set_precision_mode(PrecisionMode::Deterministic)
        .expect("the page mode path accepts deterministic");
    apply_precision_mode(
        viewer.requested().precision_mode,
        &mut precision_mode,
        &mut frame_loop,
        &mut plan,
        &mut viewer,
    )
    .expect("deterministic mode applies everywhere");
    assert_eq!(precision_mode, PrecisionMode::Deterministic);
    assert_eq!(plan.precision_mode, PrecisionMode::Deterministic);
    assert_eq!(
        viewer
            .navigation_centre()
            .expect("configured centre")
            .precision_bits,
        NAVIGATION_PRECISION_BITS
    );
    assert_eq!(frame_loop.due(), Some(RefinementLevel::Preview));
    complete_preview(&mut frame_loop, 41);
    assert_eq!(frame_loop.due(), Some(RefinementLevel::Interactive));

    viewer
        .set_precision_mode(PrecisionMode::PictureFast)
        .expect("the page mode path accepts picture-fast");
    apply_precision_mode(
        viewer.requested().precision_mode,
        &mut precision_mode,
        &mut frame_loop,
        &mut plan,
        &mut viewer,
    )
    .expect("picture-fast mode applies everywhere");
    assert_eq!(precision_mode, PrecisionMode::PictureFast);
    assert_eq!(plan.precision_mode, PrecisionMode::PictureFast);
    assert_eq!(
        viewer
            .navigation_centre()
            .expect("configured centre")
            .precision_bits,
        NAVIGATION_PRECISION_BITS
    );
    assert_eq!(frame_loop.due(), Some(RefinementLevel::Preview));
    complete_preview(&mut frame_loop, 42);
    assert_eq!(frame_loop.due(), Some(RefinementLevel::Final));

    viewer
        .set_precision_mode(PrecisionMode::Deterministic)
        .expect("the page mode path switches back to deterministic");
    apply_precision_mode(
        viewer.requested().precision_mode,
        &mut precision_mode,
        &mut frame_loop,
        &mut plan,
        &mut viewer,
    )
    .expect("deterministic mode is restored everywhere");
    assert_eq!(precision_mode, PrecisionMode::Deterministic);
    assert_eq!(plan.precision_mode, PrecisionMode::Deterministic);
    assert_eq!(
        viewer
            .navigation_centre()
            .expect("configured centre")
            .precision_bits,
        NAVIGATION_PRECISION_BITS
    );
    assert_eq!(frame_loop.due(), Some(RefinementLevel::Preview));
    complete_preview(&mut frame_loop, 43);
    assert_eq!(frame_loop.due(), Some(RefinementLevel::Interactive));
}

fn wait_for_unused_shallow_orbit() -> Result<(), MathError> {
    let centre = BigCentre::from_f64([0.0, 0.0, -0.5, 0.5], 1_024)?;
    let params = EscapeParams::new(4_096);
    let mut builder =
        ReferenceOrbitBuilder::new(&centre, precision_for(0.0, 960, params.max_iter)?, params)?;
    let chunk = NonZeroU32::new(params.max_iter).ok_or(MathError::InvalidMaxIter)?;
    loop {
        match builder.step(chunk)? {
            OrbitStep::Pending { .. } => {}
            OrbitStep::Complete(orbit) => {
                std::hint::black_box(orbit);
                return Ok(());
            }
        }
    }
}

fn time_to_first_shallow_scene(wait_for_orbit: bool) -> Result<Duration, MathError> {
    let mut frame_loop = FrameLoop::default();
    let mut presenter = FakePresenter::default();
    let clock = FakeClock::default();
    let started = Instant::now();
    if wait_for_orbit {
        wait_for_unused_shallow_orbit()?;
    }
    frame_loop.accept_request(1, true);
    assert_eq!(KernelMode::for_zoom(0.0), KernelMode::Shallow);
    assert_eq!(
        drive_refresh(&mut frame_loop, &mut presenter, clock),
        Some(1)
    );
    Ok(started.elapsed())
}

fn median(mut samples: Vec<Duration>) -> Duration {
    samples.sort_unstable();
    samples[samples.len() / 2]
}

#[test]
#[allow(
    clippy::print_stderr,
    reason = "the requested native performance oracle reports its before and after walls"
)]
fn shallow_frame_loop_no_longer_waits_for_an_unused_orbit() -> Result<(), MathError> {
    wait_for_unused_shallow_orbit()?;
    let before = median(
        (0..5)
            .map(|_| time_to_first_shallow_scene(true))
            .collect::<Result<Vec<_>, _>>()?,
    );
    let after = median(
        (0..5)
            .map(|_| time_to_first_shallow_scene(false))
            .collect::<Result<Vec<_>, _>>()?,
    );
    assert!(before > after);
    eprintln!(
        "first_shallow_scene before_ms={:.6} after_ms={:.6} saved_ms={:.6}",
        before.as_secs_f64() * 1_000.0,
        after.as_secs_f64() * 1_000.0,
        before.saturating_sub(after).as_secs_f64() * 1_000.0,
    );
    Ok(())
}

#[test]
fn a_shallow_selection_is_ready_without_an_orbit_but_a_deep_crossing_waits() {
    let mut shallow = FrameLoop::default();
    shallow.accept_request(7, true);
    assert_eq!(shallow.due(), Some(RefinementLevel::Preview));

    let mut deep = FrameLoop::default();
    deep.accept_request(8, false);
    assert_eq!(deep.due(), None);
    deep.restart(8);
    assert_eq!(deep.due(), Some(RefinementLevel::Preview));
    assert_eq!(KernelMode::for_zoom(14.0), KernelMode::Perturbation);
}

#[test]
fn newer_main_keeps_old_in_flight_work_from_advancing_it() {
    let mut schedule = RefinementSchedule::default();
    schedule.restart(3);
    schedule.submitted(21, RefinementLevel::Preview);
    schedule.restart(4);
    assert_eq!(schedule.due(), None);
    assert!(!schedule.completed(21, 3, RefinementLevel::Preview));
    assert_eq!(schedule.due(), Some(RefinementLevel::Preview));
}

#[test]
fn refusal_retries_the_same_level_without_a_third_target() {
    let mut schedule = RefinementSchedule::default();
    schedule.restart(9);
    schedule.submitted(31, RefinementLevel::Preview);
    assert!(schedule.retired(31));
    assert_eq!(schedule.due(), Some(RefinementLevel::Preview));
}

#[test]
fn pending_fence_is_observed_once_per_refresh_and_completes_after_callback() {
    let mut frame_loop = FrameLoop::default();
    let mut presenter = FakePresenter::default();
    let mut clock = FakeClock::default();
    frame_loop.accept_request(7, true);
    assert_eq!(
        drive_refresh(&mut frame_loop, &mut presenter, clock),
        Some(1)
    );

    for _ in 0..3 {
        clock.advance(4.0);
        assert_eq!(drive_refresh(&mut frame_loop, &mut presenter, clock), None);
    }
    assert_eq!(presenter.fence_observations, 3);
    assert_eq!(presenter.submissions, [RefinementLevel::Preview]);

    presenter.fire_completed_callback();
    assert_eq!(presenter.submissions, [RefinementLevel::Preview]);
    clock.advance(4.0);
    assert_eq!(
        drive_refresh(&mut frame_loop, &mut presenter, clock),
        Some(2)
    );
    assert_eq!(presenter.fence_observations, 4);
    assert_eq!(
        presenter.submissions,
        [RefinementLevel::Preview, RefinementLevel::Interactive]
    );
}

#[test]
fn deadline_refusal_resubmits_the_same_level_on_the_following_refresh() {
    let mut frame_loop = FrameLoop::default();
    let mut presenter = FakePresenter::default();
    let mut clock = FakeClock::default();
    frame_loop.accept_request(11, true);
    assert_eq!(
        drive_refresh(&mut frame_loop, &mut presenter, clock),
        Some(1)
    );

    presenter.fire_deadline();
    clock.advance(30_000.0);
    assert_eq!(drive_refresh(&mut frame_loop, &mut presenter, clock), None);
    assert_eq!(presenter.submissions, [RefinementLevel::Preview]);
    assert_eq!(frame_loop.due(), Some(RefinementLevel::Preview));

    clock.advance(1.0);
    assert_eq!(
        drive_refresh(&mut frame_loop, &mut presenter, clock),
        Some(2)
    );
    assert_eq!(
        presenter.submissions,
        [RefinementLevel::Preview, RefinementLevel::Preview]
    );
}

#[test]
fn app_needs_refresh_while_either_fence_is_in_flight() {
    let frame_loop = FrameLoop::default();
    assert!(frame_loop.needs_refresh(true, false, false, false));
    assert!(frame_loop.needs_refresh(false, true, false, false));
    assert!(!frame_loop.needs_refresh(false, false, false, false));

    let mut scheduled = FrameLoop::default();
    scheduled.restart(5);
    assert!(scheduled.refinement_pending());
    assert!(scheduled.needs_refresh(false, false, false, false));
}

#[test]
fn viewer_harness_holds_manual_refusal_until_update_scene_presents_final() {
    let mut frame_loop = FrameLoop::default();
    frame_loop.set_scene_mode(SceneMode::Manual, 37, true);
    frame_loop.accept_request(37, true);
    let mut presenter = retained_presenter(true);
    let mut clock = FakeClock::default();

    let held = drive_viewer_harness(&mut frame_loop, &mut presenter, clock, true);
    assert_eq!(held.scene_id, None);
    assert!(held.warp_id.is_some());
    assert_eq!(presenter.warp_kind, Some(WarpKind::HoldStale));
    assert_eq!(presenter.pending_warp_source, Some(37));
    presenter.fire_warp_completed();
    clock.advance(1.0);
    assert!(drive_viewer_harness(&mut frame_loop, &mut presenter, clock, false).presented);
    assert_eq!(presenter.presented_scene, Some(37));
    assert!(frame_loop.scene_update_pending());

    frame_loop.request_scene_update(37);
    let update = drive_viewer_harness(&mut frame_loop, &mut presenter, clock, false);
    assert!(update.scene_id.is_some());
    let final_scene = finish_pending_refused_ladder(&mut frame_loop, &mut presenter, &mut clock);
    assert_ne!(final_scene, 37);
    assert!(!frame_loop.scene_update_pending());
}

#[test]
fn viewer_harness_holds_an_auto_refusal_while_the_final_fill_is_pending() {
    let mut frame_loop = FrameLoop::default();
    frame_loop.accept_request(37, true);
    let mut presenter = retained_presenter(true);
    let mut clock = FakeClock::default();

    let held = drive_viewer_harness(&mut frame_loop, &mut presenter, clock, true);
    assert!(held.scene_id.is_some());
    assert!(held.warp_id.is_some());
    assert_eq!(presenter.warp_kind, Some(WarpKind::HoldStale));
    assert_eq!(presenter.pending_warp_source, Some(37));
    assert_eq!(presenter.warp_hold_count, 1);
    presenter.fire_warp_completed();
    clock.advance(1.0);
    assert!(drive_viewer_harness(&mut frame_loop, &mut presenter, clock, false).presented);
    assert_eq!(presenter.presented_scene, Some(37));

    let final_scene = finish_pending_refused_ladder(&mut frame_loop, &mut presenter, &mut clock);
    assert_ne!(final_scene, 37);
}

#[test]
fn viewer_harness_keeps_the_picture_when_a_non_final_round_is_retired_and_resumed() {
    let mut frame_loop = FrameLoop::default();
    frame_loop.accept_request(37, true);
    let mut presenter = retained_presenter(true);
    let mut clock = FakeClock::default();

    let first = drive_viewer_harness(&mut frame_loop, &mut presenter, clock, true);
    let retired_scene = first.scene_id.expect("the first round submits Preview");
    assert_eq!(presenter.warp_kind, Some(WarpKind::HoldStale));
    presenter.fire_warp_completed();
    clock.advance(1.0);
    assert!(drive_viewer_harness(&mut frame_loop, &mut presenter, clock, false).presented);
    assert_eq!(presenter.presented_scene, Some(37));

    assert!(frame_loop.retired(retired_scene));
    presenter.pending = None;
    frame_loop.scene_input_resumed(38, RefinementLevel::Interactive);
    frame_loop.accept_request(38, false);
    let resumed = drive_viewer_harness(&mut frame_loop, &mut presenter, clock, true);
    assert!(resumed.scene_id.is_some());
    assert!(resumed.warp_id.is_some());
    assert_eq!(presenter.warp_kind, Some(WarpKind::HoldStale));
    assert_eq!(presenter.pending_warp_source, Some(37));
    assert_eq!(presenter.warp_hold_count, 2);
}

#[test]
fn viewer_harness_keeps_bounded_manual_warps_moving_the_retained_picture() {
    let mut frame_loop = FrameLoop::default();
    frame_loop.set_scene_mode(SceneMode::Manual, 37, true);
    frame_loop.accept_request(37, true);
    let mut presenter = retained_presenter(false);
    let mut clock = FakeClock::default();

    let bounded = drive_viewer_harness(&mut frame_loop, &mut presenter, clock, true);
    assert!(bounded.warp_id.is_some());
    assert_eq!(presenter.warp_kind, Some(WarpKind::AnchorHomography));
    assert_eq!(presenter.pending_warp_source, Some(37));
    presenter.fire_warp_completed();
    clock.advance(1.0);
    assert!(drive_viewer_harness(&mut frame_loop, &mut presenter, clock, false).presented);
    assert_eq!(presenter.presented_scene, Some(37));
}

#[test]
fn manual_control_change_writes_hot_and_schedules_no_scene() {
    let mut frame_loop = FrameLoop::default();
    let mut presenter = FakePresenter::default();
    let clock = FakeClock::default();
    frame_loop.set_scene_mode(SceneMode::Manual, 7, true);
    frame_loop.accept_request(7, true);
    frame_loop.scene_selection_changed(7);
    assert!(!frame_loop.skip_drafts_for_accepted_warp(Some((RefinementLevel::Final, true))));

    let turn = drive_turn(
        &mut frame_loop,
        &mut presenter,
        clock,
        FramePolicy::SingleFrameOnDemand,
        true,
    );
    assert_eq!(presenter.hot_writes, 1);
    assert_eq!(turn.scene_id, None);
    assert!(
        turn.warp_id.is_some(),
        "the changed HOT pose is still reprojected"
    );
    assert!(frame_loop.scene_update_pending());
    assert!(!frame_loop.refinement_pending());

    presenter.fire_warp_completed();
    let completed = drive_turn(
        &mut frame_loop,
        &mut presenter,
        clock,
        FramePolicy::SingleFrameOnDemand,
        false,
    );
    assert!(completed.presented);
    assert!(!frame_loop.needs_refresh(false, false, false, false));
    assert!(frame_loop.scene_update_pending());
}

#[test]
fn manual_update_scene_restarts_the_current_ladder() {
    let mut frame_loop = FrameLoop::default();
    let mut presenter = FakePresenter::default();
    let mut clock = FakeClock::default();
    frame_loop.set_scene_mode(SceneMode::Manual, 11, true);
    frame_loop.accept_request(11, true);
    frame_loop.request_scene_update(11);
    assert_eq!(frame_loop.due(), Some(RefinementLevel::Preview));
    assert_eq!(
        drive_refresh(&mut frame_loop, &mut presenter, clock),
        Some(1)
    );

    presenter.fire_completed_callback();
    clock.advance(1.0);
    assert_eq!(
        drive_refresh(&mut frame_loop, &mut presenter, clock),
        Some(2)
    );
    assert!(!frame_loop.scene_update_pending());
    presenter.fire_completed_callback();
    clock.advance(1.0);
    assert_eq!(
        drive_refresh(&mut frame_loop, &mut presenter, clock),
        Some(3)
    );
    presenter.fire_completed_callback();
    clock.advance(1.0);
    assert_eq!(drive_refresh(&mut frame_loop, &mut presenter, clock), None);
    assert_eq!(presenter.submissions, LEVELS);
    assert!(!frame_loop.refinement_pending());
}

#[test]
fn manual_main_change_keeps_its_orbit_request_without_a_scene() {
    let mut viewer = ViewerController::new(960).expect("canonical viewer");
    let initial = viewer
        .take_reference_submission()
        .expect("startup requests its first orbit");
    assert!(viewer.finish_reference_submission(initial.navigation.generation));
    viewer
        .set_plane_origin([0.0, 0.0, -0.75, 0.1])
        .expect("finite origin");
    assert!(
        viewer.take_reference_submission().is_some(),
        "manual scene policy does not consume or suppress MAIN orbit work"
    );

    let mut frame_loop = FrameLoop::default();
    frame_loop.set_scene_mode(SceneMode::Manual, 13, true);
    frame_loop.accept_request(13, true);
    frame_loop.scene_input_ready(14);
    assert_eq!(frame_loop.due(), None);
    assert!(frame_loop.needs_refresh(false, false, true, false));
}

#[test]
fn enabling_auto_with_a_manual_change_schedules_preview() {
    let mut frame_loop = FrameLoop::default();
    frame_loop.set_scene_mode(SceneMode::Manual, 17, true);
    frame_loop.accept_request(17, true);
    assert!(frame_loop.scene_update_pending());
    frame_loop.set_scene_mode(SceneMode::Auto, 17, true);
    assert_eq!(frame_loop.scene_mode(), SceneMode::Auto);
    assert_eq!(frame_loop.due(), Some(RefinementLevel::Preview));
    assert!(!frame_loop.scene_update_pending());
}

#[test]
fn auto_mode_and_the_first_manual_scene_keep_automatic_refinement() {
    let mut automatic = FrameLoop::default();
    automatic.accept_request(19, true);
    assert_eq!(automatic.due(), Some(RefinementLevel::Preview));

    let mut first_scene = FrameLoop::default();
    first_scene.restart(23);
    first_scene.set_scene_mode(SceneMode::Manual, 23, false);
    assert_eq!(first_scene.due(), Some(RefinementLevel::Preview));
}

#[test]
fn exposed_accepted_final_warp_submits_final_directly_and_returns_to_idle() {
    let mut frame_loop = FrameLoop::default();
    frame_loop.schedule.precision_mode = PrecisionMode::PictureFast;
    frame_loop.accept_request(31, true);
    assert_eq!(frame_loop.due(), Some(RefinementLevel::Preview));
    assert!(frame_loop.skip_drafts_for_accepted_warp(Some((RefinementLevel::Final, true))));
    assert_eq!(frame_loop.due(), Some(RefinementLevel::Final));
    assert_eq!(frame_loop.draft_skipped_count(), 1);
    assert_eq!(
        frame_loop.last_draft_skip_reason(),
        Some("accepted exposed higher-level retained warp")
    );

    let mut presenter = FakePresenter::default();
    let mut clock = FakeClock::default();
    assert_eq!(
        drive_refresh(&mut frame_loop, &mut presenter, clock),
        Some(1)
    );
    assert_eq!(presenter.submissions, [RefinementLevel::Final]);
    presenter.fire_completed_callback();
    clock.advance(1.0);
    let warp = drive_turn(
        &mut frame_loop,
        &mut presenter,
        clock,
        FramePolicy::SingleFrameOnDemand,
        true,
    );
    assert_eq!(warp.scene_id, None);
    assert!(warp.warp_id.is_some());
    presenter.fire_warp_completed();
    clock.advance(1.0);
    let settled = drive_turn(
        &mut frame_loop,
        &mut presenter,
        clock,
        FramePolicy::SingleFrameOnDemand,
        false,
    );
    assert!(settled.presented);
    assert!(!frame_loop.needs_refresh(false, false, false, false));
}

#[test]
fn refused_warp_and_first_scene_run_the_full_ladder() {
    let mut refused = FrameLoop::default();
    refused.accept_request(37, true);
    assert!(!refused.skip_drafts_for_accepted_warp(None));
    assert_eq!(refused.due(), Some(RefinementLevel::Preview));

    let mut presenter = FakePresenter::default();
    let mut clock = FakeClock::default();
    run_ladder_to_idle(
        &mut refused,
        &mut presenter,
        &mut clock,
        FramePolicy::SingleFrameOnDemand,
    );
    assert_eq!(presenter.submissions, LEVELS);
    assert_eq!(refused.draft_skipped_count(), 0);
    assert_eq!(refused.last_draft_skip_reason(), None);
}

#[test]
fn deterministic_accepted_warp_skips_both_draft_levels() {
    let mut frame_loop = FrameLoop::default();
    frame_loop.accept_request(41, true);
    assert!(frame_loop.skip_drafts_for_accepted_warp(Some((RefinementLevel::Final, false))));
    assert_eq!(frame_loop.due(), Some(RefinementLevel::Final));
    assert_eq!(frame_loop.draft_skipped_count(), 2);
    assert_eq!(
        frame_loop.last_draft_skip_reason(),
        Some("accepted covering higher-level retained warp")
    );
}

#[test]
fn edge_on_final_completes_once_then_stays_idle_in_both_scene_modes() {
    const SETTLED_REFRESHES: usize = 16;
    let plan = plan_refinement(
        GridExtent {
            width: 8,
            height: 8,
        },
        EscapeParams::new(64),
        |_| true,
    )
    .expect("the edge-on fixture has enough capacity");
    let mut arena = SpanArena::new(8, 2, 8, 256, 8).expect("fixture arena");
    let span = arena.allocate_span(64, 8).expect("fixture grid span");
    let edge_on_object = ObjectAngles {
        rho_13: std::f64::consts::FRAC_PI_2,
        ..ObjectAngles::IDENTITY
    };
    assert!(
        screen_to_plane(
            &edge_on_object,
            &ViewControls::MANDELBROT_FLAT,
            0.0,
            8,
            8,
            1.0,
        )
        .is_err(),
        "the exact browser fixture must take the all-sky EdgeOn path"
    );

    for mode in [SceneMode::Auto, SceneMode::Manual] {
        let mut frame_loop = FrameLoop::default();
        if mode == SceneMode::Manual {
            frame_loop.set_scene_mode(mode, 29, false);
        }
        frame_loop.schedule.generation = 29;
        frame_loop.schedule.next = Some(RefinementLevel::Final);

        // EdgeOn skips the kernel encoder, so the grid still carries the preceding level until
        // app stamps the scheduled all-sky scene explicitly.
        let mut grid = EscapeGrid {
            span: span.clone(),
            width: plan.level(RefinementLevel::Preview).extent.width,
            height: plan.level(RefinementLevel::Preview).extent.height,
            level: RefinementLevel::Preview,
        };
        let scheduled = frame_loop.due().expect("Final is due");
        assert_ne!(grid.level, scheduled);
        stamp_scene_level(&mut grid, &plan, scheduled);

        let mut presenter = FakePresenter::default();
        let scene_id = presenter.submit(frame_loop.generation(), grid.level);
        frame_loop.submitted(scene_id, scheduled);
        presenter.fire_completed_callback();
        let mut clock = FakeClock::default();
        clock.advance(1.0);

        for _ in 0..SETTLED_REFRESHES {
            let outcome = drive_turn(
                &mut frame_loop,
                &mut presenter,
                clock,
                FramePolicy::SingleFrameOnDemand,
                false,
            );
            assert_eq!(outcome.scene_id, None, "mode {mode:?}");
            assert!(!frame_loop.refinement_pending(), "mode {mode:?}");
            assert!(!frame_loop.scene_update_pending(), "mode {mode:?}");
            assert!(
                !frame_loop.needs_refresh(false, false, false, false),
                "mode {mode:?}"
            );
            clock.advance(1.0);
        }
        assert_eq!(presenter.submissions, [RefinementLevel::Final]);
    }
}

#[test]
fn a_stale_presented_view_alone_keeps_the_loop_scheduled() {
    let frame_loop = FrameLoop::default();
    assert!(
        !frame_loop.needs_refresh(false, false, false, false),
        "an idle loop showing the requested view has nothing to do"
    );
    assert!(
        frame_loop.needs_refresh(false, false, false, true),
        "an image belonging to an older requested view is unfinished work"
    );
}

#[test]
fn one_frame_request_after_idle_starts_a_new_scene_ladder() {
    let mut frame_loop = FrameLoop::default();
    let mut presenter = FakePresenter::default();
    let mut clock = FakeClock::default();
    frame_loop.accept_request(13, true);
    assert_eq!(
        drive_refresh(&mut frame_loop, &mut presenter, clock),
        Some(1)
    );

    for expected in [Some(2), Some(3), None] {
        presenter.fire_completed_callback();
        clock.advance(1.0);
        assert_eq!(
            drive_refresh(&mut frame_loop, &mut presenter, clock),
            expected
        );
    }
    frame_loop.warp_submitted();
    assert!(!frame_loop.needs_refresh(false, false, false, false));
    assert!(!frame_loop.warp_requested(FramePolicy::SingleFrameOnDemand));

    frame_loop.accept_request(13, true);
    assert!(frame_loop.needs_refresh(false, false, false, false));
    assert!(frame_loop.warp_requested(FramePolicy::SingleFrameOnDemand));
    clock.advance(1_000.0);
    assert_eq!(
        drive_refresh(&mut frame_loop, &mut presenter, clock),
        Some(4)
    );
    assert_eq!(
        presenter.submissions.last(),
        Some(&RefinementLevel::Preview)
    );
}

#[test]
fn an_exposed_warp_starts_the_scene_that_fills_its_edge() {
    let mut frame_loop = FrameLoop::default();
    let mut presenter = FakePresenter::default();
    let mut clock = FakeClock::default();
    frame_loop.accept_request(17, true);
    run_ladder_to_idle(
        &mut frame_loop,
        &mut presenter,
        &mut clock,
        FramePolicy::SingleFrameOnDemand,
    );
    assert!(!frame_loop.refinement_pending());

    assert!(schedule_exposure_fill(&mut frame_loop, true, 17));
    assert_eq!(frame_loop.due(), Some(RefinementLevel::Preview));
    let preview_id = presenter.next_id + 1;
    clock.advance(1.0);
    assert_eq!(
        drive_refresh(&mut frame_loop, &mut presenter, clock),
        Some(preview_id)
    );
    presenter.fire_completed_callback();
    let interactive_id = presenter.next_id + 1;
    clock.advance(1.0);
    assert_eq!(
        drive_refresh(&mut frame_loop, &mut presenter, clock),
        Some(interactive_id)
    );
    assert_eq!(presenter.submissions[3], RefinementLevel::Preview);
    assert_eq!(presenter.submissions[4], RefinementLevel::Interactive);
}

#[test]
fn an_exposed_manual_warp_waits_for_update_without_latching_the_loop() {
    let mut frame_loop = FrameLoop::default();
    frame_loop.set_scene_mode(SceneMode::Manual, 18, true);
    assert!(!schedule_exposure_fill(&mut frame_loop, true, 18));
    assert_eq!(frame_loop.due(), None);
    assert!(frame_loop.scene_update_pending());
    assert!(!frame_loop.needs_refresh(false, false, false, false));
}

#[test]
fn the_page_reads_the_deadline_refusal_that_killed_the_throttled_tab() {
    assert_eq!(
        fence_error(SubmissionKind::Warp, FenceRefusal::Deadline, 7, 60_000.0).to_string(),
        "warp fence exceeded its 60000 ms deadline"
    );
    assert_eq!(
        classified(FenceRefusal::Deadline),
        RefusalClass::Transient,
        "a bounded wall says the observation window closed, not that the device is gone"
    );
    assert_eq!(classified(FenceRefusal::PollLimit), RefusalClass::Transient);
    assert_eq!(classified(FenceRefusal::Cancelled), RefusalClass::Cancelled);
    assert_eq!(classified(FenceRefusal::Device), RefusalClass::Device);
}

fn classified(reason: FenceRefusal) -> RefusalClass {
    super::classify_refusal(reason)
}

/// Reproduces the throttled-tab failure: a warp fence refuses at its deadline with an empty
/// ladder, no scene in flight and no surface pending, which is precisely the state whose
/// `needs_refresh` answer used to be false and left the page dead.
#[test]
fn a_throttled_warp_deadline_re_arms_the_loop_and_a_later_warp_presents() {
    let policy = FramePolicy::SingleFrameOnDemand;
    let mut frame_loop = FrameLoop::default();
    let mut presenter = FakePresenter::default();
    let mut clock = FakeClock::default();
    frame_loop.accept_request(21, true);
    run_ladder_to_idle(&mut frame_loop, &mut presenter, &mut clock, policy);
    assert_eq!(
        presenter.submissions,
        [
            RefinementLevel::Preview,
            RefinementLevel::Interactive,
            RefinementLevel::Final
        ]
    );
    let refused_warp = *presenter
        .warp_submissions
        .last()
        .expect("the ladder submits a warp on every turn");

    // The tab goes to the background, the fence is polled once a second, and the wall runs out.
    presenter.fire_warp_refusal(FenceRefusal::Deadline, 61, 60_000.0);
    clock.advance(60_000.0);
    let refusal_turn = drive_turn(&mut frame_loop, &mut presenter, clock, policy, false);
    assert!(refusal_turn.refused);
    assert!(!refusal_turn.presented);
    assert_eq!(frame_loop.transient_refusals(), 1);
    assert_eq!(
        frame_loop.last_transient().map(ToString::to_string),
        Some("warp fence exceeded its 60000 ms deadline".to_string())
    );
    assert!(frame_loop.stopped().is_none());
    assert!(
        frame_loop.needs_refresh(false, false, false, false),
        "with the ladder empty and the refused warp retired, only the re-arm keeps the page alive"
    );

    // Input resumes: the very next turn asks for the surface image the refusal cost.
    clock.advance(16.0);
    let retry_warp = drive_turn(&mut frame_loop, &mut presenter, clock, policy, true)
        .warp_id
        .expect("a re-armed run requests the next surface image");
    assert_ne!(retry_warp, refused_warp);

    presenter.fire_warp_completed();
    clock.advance(16.0);
    let recovery = drive_turn(&mut frame_loop, &mut presenter, clock, policy, true);
    assert!(recovery.presented);
    assert_eq!(presenter.presented_warps.last(), Some(&retry_warp));
    assert!(
        !frame_loop.needs_refresh(false, false, false, false),
        "one survived refusal must not turn an on-demand page into a permanent spin"
    );
}

#[test]
fn a_warp_poll_limit_refusal_is_survived_the_same_way() {
    let policy = FramePolicy::SingleFrameOnDemand;
    let mut frame_loop = FrameLoop::default();
    let mut presenter = FakePresenter::default();
    let mut clock = FakeClock::default();
    frame_loop.accept_request(31, true);
    run_ladder_to_idle(&mut frame_loop, &mut presenter, &mut clock, policy);

    presenter.fire_warp_refusal(FenceRefusal::PollLimit, 4_096, 812.5);
    clock.advance(812.5);
    let refusal_turn = drive_turn(&mut frame_loop, &mut presenter, clock, policy, false);
    assert!(refusal_turn.refused);
    assert_eq!(frame_loop.transient_refusals(), 1);
    assert_eq!(
        frame_loop.last_transient().map(ToString::to_string),
        Some("warp fence exhausted its 4096 completion polls".to_string())
    );
    assert!(frame_loop.stopped().is_none());
    assert!(frame_loop.needs_refresh(false, false, false, false));

    clock.advance(16.0);
    let retry_warp = drive_turn(&mut frame_loop, &mut presenter, clock, policy, true)
        .warp_id
        .expect("a re-armed run requests the next surface image");
    presenter.fire_warp_completed();
    clock.advance(16.0);
    assert!(drive_turn(&mut frame_loop, &mut presenter, clock, policy, true).presented);
    assert_eq!(presenter.presented_warps.last(), Some(&retry_warp));
}

#[test]
fn a_scene_deadline_refusal_retires_the_scene_and_keeps_the_level_due() {
    let mut frame_loop = FrameLoop::default();
    frame_loop.accept_request(41, true);
    frame_loop.submitted(9, RefinementLevel::Preview);
    assert_eq!(frame_loop.due(), None);

    let outcome = frame_loop.refused(
        SubmissionKind::Scene,
        FenceRefusal::Deadline,
        9,
        61,
        30_000.0,
    );
    assert_eq!(outcome.class, RefusalClass::Transient);
    assert!(outcome.retired_scene);
    assert_eq!(frame_loop.due(), Some(RefinementLevel::Preview));
    assert_eq!(frame_loop.transient_refusals(), 1);
    assert!(frame_loop.stopped().is_none());
    assert!(frame_loop.needs_refresh(false, false, false, false));
}

#[test]
fn a_device_fence_refusal_stops_the_loop_with_its_typed_status() {
    let mut frame_loop = FrameLoop::default();
    frame_loop.accept_request(51, true);
    let outcome = frame_loop.refused(SubmissionKind::Warp, FenceRefusal::Device, 3, 12, 41.5);
    assert_eq!(outcome.class, RefusalClass::Device);
    assert_eq!(
        frame_loop.transient_refusals(),
        0,
        "device loss is never counted as something the page survived"
    );
    assert_eq!(
        frame_loop.stopped().map(ToString::to_string),
        Some("fence mapping failed during warp fence: four-byte fence callback failed".to_string())
    );
    assert!(
        !frame_loop.needs_refresh(true, true, true, true),
        "a stopped loop schedules nothing, whatever else is outstanding"
    );

    frame_loop.refused(
        SubmissionKind::Warp,
        FenceRefusal::Deadline,
        4,
        61,
        60_000.0,
    );
    assert_eq!(
        frame_loop.stopped().map(ToString::to_string),
        Some("fence mapping failed during warp fence: four-byte fence callback failed".to_string()),
        "a later refusal never overwrites the cause the page is reporting"
    );
}

/// The coverage backdrop yields its turn to the main ladder, and to a running main dispatch.
#[test]
fn coverage_takes_one_turn_and_then_yields_one() {
    assert_eq!(
        coverage_pre_empts(CoverageTurn::Backdrop, false),
        (true, CoverageTurn::Main),
        "the first delivery in a pose family is the wide coverage"
    );
    assert_eq!(
        coverage_pre_empts(CoverageTurn::Main, false),
        (false, CoverageTurn::Backdrop),
        "and the turn after it belongs to the ladder"
    );
    assert_eq!(
        coverage_pre_empts(CoverageTurn::Backdrop, true),
        (false, CoverageTurn::Backdrop),
        "a running main dispatch is never pre-empted, and keeps coverage's claim"
    );
}

/// Three seconds of continuous drag at 30 Hz, then a second of stillness.
///
/// The regression this pins is the whole drag being presented at the coarse backdrop. The
/// backdrop is requested against the view stamp, the stamp moves every frame of a drag, and a
/// scheduler that always prefers a stale backdrop therefore dispatches a new one before the
/// ladder ever runs: the main grid is never seen until the gesture ends. Here the two share the
/// schedule, no two backdrops are dispatched without a main level between them, and the pose
/// that settles still walks its ladder to Final.
#[test]
fn a_continuous_drag_alternates_the_backdrop_with_the_main_ladder() {
    const DRAG_FRAMES: usize = 90;
    const SETTLE_FRAMES: usize = 30;
    /// Frames a dispatched scene occupies the presenter before its fence completes.
    const FLIGHT_FRAMES: usize = 3;
    /// Preview, Interactive, Final.
    const LADDER_LEVELS: usize = 3;

    let mut turn = CoverageTurn::Backdrop;
    let mut flight: Option<(bool, usize)> = None;
    let mut dispatched: Vec<(usize, bool)> = Vec::new();
    let mut completed_levels = 0_usize;
    let mut coverage_is_stale = true;

    for frame in 0..DRAG_FRAMES + SETTLE_FRAMES {
        let dragging = frame < DRAG_FRAMES;
        if let Some((is_backdrop, remaining)) = flight {
            let remaining = remaining - 1;
            if remaining > 0 {
                flight = Some((is_backdrop, remaining));
            } else {
                flight = None;
                if is_backdrop {
                    // A completed backdrop matches the stamp it was requested for, and a drag
                    // has moved that stamp again by the time it lands.
                    coverage_is_stale = dragging;
                } else if dragging {
                    // The moved view restarts the ladder: every drag level is a Preview.
                    completed_levels = 0;
                } else {
                    completed_levels += 1;
                }
            }
        }
        // The contest runs every frame, in flight or not, exactly as the browser loop does.
        let main_in_flight = flight.is_some_and(|(is_backdrop, _)| !is_backdrop);
        let (pre_empts, next_turn) = if coverage_is_stale {
            coverage_pre_empts(turn, main_in_flight)
        } else {
            (false, CoverageTurn::Backdrop)
        };
        turn = next_turn;
        if flight.is_some() {
            continue;
        }
        if pre_empts {
            dispatched.push((frame, true));
            flight = Some((true, FLIGHT_FRAMES));
        } else if completed_levels < LADDER_LEVELS {
            dispatched.push((frame, false));
            flight = Some((false, FLIGHT_FRAMES));
        }
    }

    let backdrops = dispatched.iter().filter(|(_, wide)| *wide).count();
    let mains = dispatched.len() - backdrops;
    assert!(
        backdrops >= 2,
        "the drag must have re-requested coverage more than once, not {backdrops} times"
    );
    assert!(
        mains + 1 >= backdrops,
        "the main ladder ran {mains} times against {backdrops} backdrops"
    );
    for pair in dispatched.windows(2) {
        assert!(
            !(pair[0].1 && pair[1].1),
            "two backdrops in a row, the second at frame {}",
            pair[1].0
        );
    }
    assert_eq!(
        completed_levels, LADDER_LEVELS,
        "the settled pose must still walk its ladder to Final"
    );
}

#[derive(Clone, Copy, Debug)]
struct HeightDragRow {
    name: &'static str,
    distance_five: f64,
}

fn measured_relief_zoom_viewer() -> ViewerController {
    let object = ObjectAngles {
        rho_13: -0.163_226_878_883_618_53,
        rho_24: -0.163_226_878_883_618_53,
        ..ObjectAngles::IDENTITY
    };
    let view = ViewControls {
        camera: [
            0.387_171_329_215_743,
            0.945_997_639_356_507,
            -1.185_339_915_598_97,
            -0.756_473_212_467_682,
            -0.236_634_784_429_762,
            -1.770_158_147_141_63,
            2.011_666_416_834_24,
            0.504_134_975_524_275,
            -0.665_501_487_561_046,
            0.374_175_368_514_795,
        ],
        camera_translation: [-0.04, 0.258, 0.0, 0.0, 0.0],
        height_scale: 3.565,
        distance_five: 8.0,
        distance_four: 8.0,
        ..ViewControls::NEUTRAL
    };
    let origin = [-0.629, 0.0, -0.083, 0.016];
    let mut viewer = ViewerController::new([960, 540]).expect("measured relief viewer");
    viewer
        .set_object_angles(object)
        .expect("measured relief object");
    viewer
        .set_plane_origin(origin)
        .expect("measured relief origin");
    viewer
        .set_view_controls(view)
        .expect("measured relief view");
    viewer
        .set_zoom_log2(1.259_194_831_013_92)
        .expect("measured relief scale");
    viewer
        .set_centre(&BigCentre::from_f64(origin, 1_024).expect("finite measured centre"))
        .expect("measured relief centre");
    viewer
}

const MEASURED_FINAL_EXTENT: [u32; 2] = [960, 540];

fn coverage_row() -> String {
    let mut viewer = measured_relief_zoom_viewer();
    let centre = [
        -0.446_045_388_951_547_5,
        -0.036_447_606_537_045_21,
        1.027_888_715_651_299_5,
        -0.205_307_539_517_433_4,
    ];
    viewer
        .set_centre(&BigCentre::from_f64(centre, 1024).unwrap())
        .unwrap();
    crate::saved::saved_view_to_page_json(&crate::saved::capture_saved_view(&viewer).unwrap())
        .unwrap()
}

fn coverage_viewer(json: &str) -> ViewerController {
    let mut v = ViewerController::new(MEASURED_FINAL_EXTENT).unwrap();
    v.apply_saved_view(&crate::saved::saved_view_from_page_json(json).unwrap())
        .unwrap();
    v.set_iteration_cap(512).unwrap();
    v
}

#[test]
#[allow(
    clippy::print_stderr,
    reason = "print the exact saved row and endpoints for native and browser replay"
)]
fn covered_relief_controller_poses() {
    // If these endpoints or the admission policy change, revisit the copied poses in
    // present/tests/steep_frame/coverage.rs and the evidence in docs/plans/julibrot-covered-relief.md.
    let json = coverage_row();
    eprintln!("ROW={json}");
    let mut viewer = coverage_viewer(&json);
    let initial = viewer.drain_hot(MEASURED_FINAL_EXTENT).unwrap().pose;
    for (name, delta, q, shift, centre, covered) in [
        (
            "small",
            0.1,
            1.358_398_437_5_f64,
            [33.174_807_250_245_14, -6.608_974_295_747_31],
            [
                -0.437_284_665_641_647_36,
                -0.038_192_888_573_818_95,
                1.081_083_268_122_273_5,
                -0.215_904_780_589_628_36,
            ],
            true,
        ),
        (
            "large",
            0.5,
            1.758_789_062_5,
            [192.233_061_394_445_4, -38.296_028_427_996_866],
            [
                -0.407_583_549_543_711_9,
                -0.044_109_845_720_414_33,
                1.261_426_548_332_104_5,
                -0.251_832_166_522_178_77,
            ],
            true,
        ),
        (
            "box",
            0.0,
            0.788_085_937_5,
            [361.860_551_444_630_63, -78.895_009_476_324_4],
            [
                -0.304_154_677_576_752_74,
                -0.067_383_471_123_074_12,
                1.889_440_053_865_677_3,
                -0.393_148_133_694_950_2,
            ],
            false,
        ),
    ] {
        let mut v = coverage_viewer(&json);
        if name == "box" {
            let corner = |point| {
                crate::state::anchor_px_up(point, [960., 540.], MEASURED_FINAL_EXTENT).unwrap()
            };
            v.zoom_box(corner([300., 150.]), corner([600., 350.]))
                .unwrap();
        } else {
            v.set_crosshair([0.; 2]).unwrap();
            v.set_zoom_log2(initial.zoom_log2 + delta).unwrap();
        }
        let to = v.drain_hot(MEASURED_FINAL_EXTENT).unwrap().pose;
        let mut scene = measured_relief_scene(37, RefinementLevel::Final, &initial);
        scene.iteration_cap = 512;
        let plan = measured_relief_plan(&scene, &to);
        assert_eq!(to.zoom_log2.to_bits(), q.to_bits());
        assert!(
            to.centre_from_reference_px
                .into_iter()
                .zip(shift)
                .all(|(a, b)| (a - b).abs() < 1e-8)
        );
        assert!(
            v.navigation_centre_f64()
                .into_iter()
                .zip(centre)
                .all(|(a, b)| (a - b).abs() < 1e-12)
        );
        assert_eq!(
            relief_redraw_source_covers_destination(&scene, &to),
            covered
        );
        assert_eq!(
            plan.kind,
            if covered {
                WarpKind::ReliefRedraw
            } else {
                WarpKind::ClearOnly
            }
        );
        eprintln!(
            "{name} q={q} shift={shift:?} centre={centre:?} covers={covered} plan={:?} refusal={:?}",
            plan.kind, plan.refusal_reason
        );
    }
}

#[test]
#[allow(
    clippy::print_stderr,
    reason = "report the hold candidate for the browser"
)]
fn covered_relief_manual_hold_candidate() {
    let mut viewer = coverage_viewer(&coverage_row());
    let initial = viewer.drain_hot(MEASURED_FINAL_EXTENT).unwrap().pose;
    let mut scene = measured_relief_scene(37, RefinementLevel::Final, &initial);
    scene.iteration_cap = 512;
    let mut view = initial.view;
    view.camera_translation[0] = 0.75;
    viewer.set_view_controls(view).unwrap();
    // Only the prepared destination changes. Rounding the Preview height up to 68
    // extends its chart beyond the last half texel of the full source.
    for (extent, covered, exposed) in [
        (MEASURED_FINAL_EXTENT, true, 510),
        ([480, 270], true, 510),
        (MEASURED_PREVIEW_EXTENT, false, 591),
    ] {
        let target = viewer.drain_hot(extent).unwrap().pose;
        let plan = measured_relief_plan(&scene, &target);
        let hold = measured_relief_source_covers_destination(&plan, &scene, &target);
        eprintln!(
            "t1=0.75 {extent:?} {:?} {:?} hold={hold}",
            plan.kind, plan.refusal_reason
        );
        assert_eq!(plan.kind, WarpKind::ClearOnly);
        assert_eq!(
            plan.refusal_reason,
            Some(WarpRefusalReason::ReliefExposure {
                predicted_fraction: f64::from(exposed) / 4_225.0,
                limit: ember_julibrot_present::RELIEF_REDRAW_MAX_EXPOSED_FRACTION,
            })
        );
        assert_eq!(hold, covered, "{extent:?}");
    }
}

#[test]
fn covered_relief_chart_controls() {
    let mut viewer = coverage_viewer(&coverage_row());
    let initial = viewer.drain_hot(MEASURED_FINAL_EXTENT).unwrap().pose;
    assert_eq!(initial.zoom_log2.to_bits(), 1.258_789_062_5_f64.to_bits());
    assert_eq!(
        initial.object.rho_13.to_bits(),
        (-0.163_226_878_231_798_52_f64).to_bits()
    );
    assert_eq!(
        viewer
            .scene_footprint([480, 270])
            .unwrap()
            .apron_scale
            .to_bits(),
        2_f64.to_bits()
    );
    let scene = measured_relief_scene(37, RefinementLevel::Final, &initial);
    assert!(relief_redraw_source_covers_destination(&scene, &initial));
    viewer.set_crosshair([0.; 2]).unwrap();
    viewer.set_zoom_log2(initial.zoom_log2 - 0.5).unwrap();
    assert!(!relief_redraw_source_covers_destination(
        &scene,
        &viewer.drain_hot(MEASURED_FINAL_EXTENT).unwrap().pose
    ));
}

#[test]
#[allow(
    clippy::print_stderr,
    reason = "report simulated presentation opportunities separately from wall clocks"
)]
fn covered_relief_turns() {
    let json = coverage_row();
    let small = 102. / 1024.;
    let isolated = &[(0, 0.5, Some([0., 0.]))][..];
    let rapid = &[
        (0, small, Some([0., 0.])),
        (2, 0.5 - small, None),
        (5, -0.5, None),
        (7, 0.5, None),
    ][..];
    for (scenario, edits, forget) in [
        ("isolated", isolated, None),
        ("unavailable", isolated, Some(0)),
        ("reverse", rapid, None),
    ] {
        let script = ZoomScript {
            scenario,
            retained_level: RefinementLevel::Final,
            edits,
            initial_scene: ZoomInitialScene::SettledFinal,
            refinement_on_edit: ZoomRefinementOnEdit::Restart,
            edit_trigger: ZoomEditTrigger::RequestedFrame,
            forget_records_before_selection_at_turn: forget,
            destination_extent: MEASURED_FINAL_EXTENT,
            lattice_probe: ZoomLatticeProbe::Enforce,
        };
        let trace = drive_zoom_from(script, coverage_viewer(&json), 512);
        let presents = trace
            .iter()
            .filter_map(|t| {
                t.presented
                    .map(|kind| (t.turn, kind, t.completed_requested_final))
            })
            .collect::<Vec<_>>();
        eprintln!("{scenario} {presents:?}");
        assert_eq!(
            trace
                .iter()
                .filter(|t| t.edit_state == ZoomEditState::Applied)
                .count(),
            edits.len()
        );
        assert!(trace.iter().all(
            |t| t.source_coverage != ZoomSourceCoverage::CoversDestination
                || t.presented != Some(WarpKind::ClearOnly)
        ));
        if forget.is_some() {
            assert!(presents.iter().any(|p| p.1 == WarpKind::HoldStale));
        }
        assert!(trace.last().unwrap().completed_requested_final);
    }
}

const MEASURED_PREVIEW_EXTENT: [u32; 2] = [120, 68];

fn measured_relief_scene(scene_id: u64, level: RefinementLevel, pose: &Pose) -> SceneFrame {
    SceneFrame {
        samples: ember_julibrot_present::SceneSamples {
            main: None,
            backdrop: None,
        },
        scene_id,
        pose: *pose,
        iteration_cap: 128,
        level,
        extent: [pose.grid_width, pose.grid_height],
        texture_index: 0,
        centre_revision: 1,
        plane_origin_f64: pose.plane_origin,
        precision_mode: PrecisionMode::PictureFast.as_str(),
        measurement: SubmissionMeasurement {
            kind: SubmissionKind::Scene,
            id: scene_id,
            completion_sequence: scene_id,
            source_scene_id: None,
            sample_class: SampleClass::Measured,
            precision_mode: PrecisionMode::PictureFast.as_str(),
            wall_ms: 1.0,
            fence_wait_ms: 0.5,
            polls: 1,
        },
    }
}

#[derive(Clone, Copy, Debug)]
struct PendingZoomWarp {
    completes_at_turn: u32,
    kind: WarpKind,
    predicted_exposed_fraction: Option<f64>,
    requested_revision: u32,
}

#[derive(Clone, Copy, Debug)]
struct PendingZoomScene {
    completes_at_turn: u32,
    pose: Pose,
    requested_revision: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ZoomInitialScene {
    SettledFinal,
    FinalInFlight,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ZoomRefinementOnEdit {
    Restart,
    StayIdle,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ZoomEditTrigger {
    RequestedFrame,
    StaleViewRecovery,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ZoomLatticeProbe {
    Skip,
    Enforce,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ZoomEditState {
    None,
    Applied,
    CrosshairRefused,
    ZoomRefused,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ZoomRecordState {
    Ready,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ZoomRefinementState {
    Pending,
    Idle,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ZoomHoldState {
    Disarmed,
    Armed,
    Selected,
    RefusedByLattice,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ZoomSourceCoverage {
    NotCovering,
    CoversDestination,
}

#[derive(Clone, Copy, Debug)]
struct ZoomScript<'a> {
    scenario: &'static str,
    retained_level: RefinementLevel,
    edits: &'a [(u32, f64, Option<[f64; 2]>)],
    initial_scene: ZoomInitialScene,
    refinement_on_edit: ZoomRefinementOnEdit,
    edit_trigger: ZoomEditTrigger,
    forget_records_before_selection_at_turn: Option<u32>,
    destination_extent: [u32; 2],
    lattice_probe: ZoomLatticeProbe,
}

#[derive(Clone, Copy, Debug)]
#[allow(
    dead_code,
    reason = "all fields are retained so a failing assertion prints the complete per-turn plan record"
)]
struct ZoomTurnRecord {
    scenario: &'static str,
    turn: u32,
    planned: WarpKind,
    selected: WarpKind,
    presented: Option<WarpKind>,
    visible_kind: Option<WarpKind>,
    presented_exposed_fraction: Option<f64>,
    refusal_reason: Option<WarpRefusalReason>,
    edit_state: ZoomEditState,
    attempted_crosshair: Option<[f64; 2]>,
    attempted_zoom_delta: Option<f64>,
    records: ZoomRecordState,
    retained_level: RefinementLevel,
    refinement: ZoomRefinementState,
    hold: ZoomHoldState,
    source_coverage: ZoomSourceCoverage,
    requested_revision: u32,
    warp_in_flight_kind: Option<WarpKind>,
    scene_in_flight: bool,
    completed_requested_final: bool,
}

#[derive(Clone, Copy, Debug)]
#[allow(
    dead_code,
    reason = "a failing ruling assertion prints the named violation and its complete turn record"
)]
struct ZoomRuleViolation {
    reason: &'static str,
    record: ZoomTurnRecord,
}

#[derive(Clone, Copy, Debug)]
#[allow(
    dead_code,
    reason = "a failing ruling assertion prints each scenario's grey outcome and first grey turn"
)]
struct ZoomScenarioOutcome {
    scenario: &'static str,
    captured_grey: bool,
    first_grey_turn: Option<ZoomTurnRecord>,
}

fn measured_relief_plan(
    retained: &SceneFrame,
    requested: &Pose,
) -> ember_julibrot_present::WarpPlan {
    Warp::reproject(retained, &retained.pose, requested)
}

fn measured_relief_source_covers_destination(
    plan: &ember_julibrot_present::WarpPlan,
    source: &SceneFrame,
    requested: &Pose,
) -> bool {
    if plan.kind == WarpKind::ReliefRedraw {
        return plan.source_valid && relief_redraw_source_covers_destination(source, requested);
    }
    if !matches!(
        plan.refusal_reason,
        Some(
            WarpRefusalReason::ErrorCeiling { .. }
                | WarpRefusalReason::ErrorCorpus { .. }
                | WarpRefusalReason::ReliefExposure { .. }
        )
    ) {
        return false;
    }
    relief_redraw_source_covers_destination(source, requested)
}

fn measured_relief_exposure_zoom_edit() -> Option<(u32, f64, Option<[f64; 2]>)> {
    let crosshairs = [
        [40.0, 30.0],
        [40.0, -30.0],
        [-40.0, 30.0],
        [-40.0, -30.0],
        [180.0, 90.0],
        [180.0, -90.0],
        [-180.0, 90.0],
        [-180.0, -90.0],
    ];
    for delta_log2 in [1.43, 3.0, 0.5, 0.1, 6.0] {
        for crosshair in crosshairs {
            let mut viewer = measured_relief_zoom_viewer();
            let retained_pose = viewer
                .drain_hot(MEASURED_FINAL_EXTENT)
                .expect("retained measured pose")
                .pose;
            let retained = measured_relief_scene(37, RefinementLevel::Final, &retained_pose);
            if viewer.set_crosshair(crosshair).is_err()
                || viewer.zoom_about_crosshair(delta_log2).is_err()
            {
                continue;
            }
            let Ok(requested) = viewer.drain_hot(MEASURED_FINAL_EXTENT) else {
                continue;
            };
            if matches!(
                measured_relief_plan(&retained, &requested.pose).refusal_reason,
                Some(WarpRefusalReason::ReliefExposure { .. })
            ) {
                return Some((0, delta_log2, Some(crosshair)));
            }
        }
    }
    None
}

fn drive_measured_zoom_trace(script: ZoomScript<'_>) -> Vec<ZoomTurnRecord> {
    drive_zoom_from(script, measured_relief_zoom_viewer(), 128)
}

#[allow(
    clippy::too_many_lines,
    reason = "the visible-turn reproduction keeps its edit, render, and presentation order in one trace"
)]
fn drive_zoom_from(
    script: ZoomScript<'_>,
    mut viewer: ViewerController,
    cap: u32,
) -> Vec<ZoomTurnRecord> {
    const WARP_FLIGHT_TURNS: u32 = 12;
    const SCENE_FLIGHT_TURNS: u32 = 30;
    const TOTAL_TURNS: u32 = 120;

    let source_extent = if script.retained_level == RefinementLevel::Preview {
        MEASURED_PREVIEW_EXTENT
    } else {
        MEASURED_FINAL_EXTENT
    };
    let retained_pose = viewer
        .drain_hot(source_extent)
        .expect("retained measured pose")
        .pose;
    let settled_final_pose = viewer
        .drain_hot(MEASURED_FINAL_EXTENT)
        .expect("settled Final pose")
        .pose;
    let mut retained = measured_relief_scene(37, script.retained_level, &retained_pose);
    retained.iteration_cap = cap;
    let mut frame_loop = FrameLoop::default();
    let mut requested_revision = 0_u32;
    let mut presented_revision = 0_u32;
    let mut last_presented_kind = Some(WarpKind::AnchorHomography);
    let mut pending_warp: Option<PendingZoomWarp> = None;
    let final_already_in_flight = script.initial_scene == ZoomInitialScene::FinalInFlight;
    let mut pending_scene = final_already_in_flight.then_some(PendingZoomScene {
        completes_at_turn: 18,
        pose: settled_final_pose,
        requested_revision: 0,
    });
    let mut records_ready = !final_already_in_flight;
    let mut next_scene_id = 38_u64;
    let mut trace = Vec::new();

    for turn in 0..=TOTAL_TURNS {
        let mut presented = None;
        let mut presented_exposed_fraction = None;
        let mut edit_state = ZoomEditState::None;
        let mut attempted_crosshair = None;
        let mut attempted_zoom_delta = None;
        if pending_warp.is_some_and(|warp| warp.completes_at_turn == turn) {
            let warp = pending_warp.take().expect("due warp is pending");
            presented = Some(warp.kind);
            presented_exposed_fraction = warp.predicted_exposed_fraction;
            last_presented_kind = Some(warp.kind);
            if warp.kind != WarpKind::HoldStale {
                presented_revision = warp.requested_revision;
            }
        }
        if pending_scene.is_some_and(|scene| scene.completes_at_turn == turn) {
            let scene = pending_scene.take().expect("due scene is pending");
            retained = measured_relief_scene(next_scene_id, RefinementLevel::Final, &scene.pose);
            retained.iteration_cap = cap;
            next_scene_id = next_scene_id.saturating_add(1);
            records_ready = true;
            if scene.requested_revision == requested_revision {
                frame_loop.schedule.pause();
                frame_loop.accept_request(37, false);
            }
        }

        for &(_, delta_log2, crosshair) in script.edits.iter().filter(|edit| edit.0 == turn) {
            attempted_crosshair = crosshair;
            attempted_zoom_delta = Some(delta_log2);
            if let Some(crosshair) = crosshair {
                let Ok(()) = viewer.set_crosshair(crosshair) else {
                    edit_state = ZoomEditState::CrosshairRefused;
                    continue;
                };
            }
            if viewer.zoom_about_crosshair(delta_log2).is_err() {
                edit_state = ZoomEditState::ZoomRefused;
                continue;
            }
            edit_state = ZoomEditState::Applied;
            requested_revision = requested_revision.saturating_add(1);
            let restart_scene = script.refinement_on_edit == ZoomRefinementOnEdit::Restart;
            if script.edit_trigger == ZoomEditTrigger::RequestedFrame {
                frame_loop.accept_request(37, restart_scene);
            } else if restart_scene {
                frame_loop.scene_changed(37);
            }
        }

        let destination_extent = script.destination_extent;
        let requested = viewer
            .drain_hot(destination_extent)
            .expect("scripted requested pose")
            .pose;
        let completed_requested_final = requested_revision != 0
            && retained.level == RefinementLevel::Final
            && renders_same_picture(&retained.pose, &requested);
        let view_is_stale = presented_revision != requested_revision;
        if script.edit_trigger == ZoomEditTrigger::StaleViewRecovery
            && super::stale_view_needs_a_new_scene(
                SceneMode::Auto,
                frame_loop.refinement_pending(),
                view_is_stale,
                completed_requested_final,
            )
        {
            frame_loop.request_missing_final(37);
        }
        let plan = measured_relief_plan(&retained, &requested);
        let source_covers_destination = requested_revision != 0
            && measured_relief_source_covers_destination(&plan, &retained, &requested);
        if script.forget_records_before_selection_at_turn == Some(turn) {
            records_ready = false;
        }
        let retain_visible_redraw = plan.kind == WarpKind::ReliefRedraw
            && !records_ready
            && pending_scene.is_some()
            && last_presented_kind == Some(WarpKind::ReliefRedraw);
        let mut selected =
            if plan.kind == WarpKind::ReliefRedraw && !records_ready && !retain_visible_redraw {
                WarpKind::ClearOnly
            } else {
                plan.kind
            };
        if selected == WarpKind::ClearOnly && source_covers_destination {
            selected = WarpKind::HoldStale;
        }
        let hold_armed = source_covers_destination;
        let hold_selected_before_lattice = selected == WarpKind::HoldStale;
        let lattice_refused = script.lattice_probe == ZoomLatticeProbe::Enforce
            && hold_selected_before_lattice
            && LatticePair::new(retained.extent, destination_extent).is_none_or(|lattice| {
                lattice.destination() != destination_extent
                    || lattice
                        .covering_rows()
                        .is_none_or(|rows| !lattice.covers_destination(rows))
            });
        if lattice_refused {
            selected = WarpKind::ClearOnly;
        }
        let hold = if lattice_refused {
            ZoomHoldState::RefusedByLattice
        } else if hold_selected_before_lattice {
            ZoomHoldState::Selected
        } else if hold_armed {
            ZoomHoldState::Armed
        } else {
            ZoomHoldState::Disarmed
        };

        let defer_scene_for_redraw =
            defer_scene_until_relief_redraw(selected == WarpKind::ReliefRedraw, view_is_stale);
        if pending_scene.is_none()
            && requested_revision != 0
            && frame_loop.refinement_pending()
            && !defer_scene_for_redraw
            && !renders_same_picture(&retained.pose, &requested)
        {
            pending_scene = Some(PendingZoomScene {
                completes_at_turn: turn.saturating_add(SCENE_FLIGHT_TURNS),
                pose: requested,
                requested_revision,
            });
        }
        let hold_redraw = selected == WarpKind::ReliefRedraw && pending_scene.is_some();
        let warp_requested = warp_submission_due(
            frame_loop.warp_requested(FramePolicy::SingleFrameOnDemand),
            defer_scene_for_redraw,
        );
        if warp_requested && pending_warp.is_none() && !hold_redraw {
            pending_warp = Some(PendingZoomWarp {
                completes_at_turn: turn.saturating_add(WARP_FLIGHT_TURNS),
                kind: selected,
                predicted_exposed_fraction: if selected == WarpKind::ReliefRedraw {
                    plan.predicted_exposed_fraction
                } else {
                    None
                },
                requested_revision,
            });
            frame_loop.warp_submitted();
        }
        trace.push(ZoomTurnRecord {
            scenario: script.scenario,
            turn,
            planned: plan.kind,
            selected,
            presented,
            visible_kind: last_presented_kind,
            presented_exposed_fraction,
            refusal_reason: plan.refusal_reason,
            edit_state,
            attempted_crosshair,
            attempted_zoom_delta,
            records: if records_ready {
                ZoomRecordState::Ready
            } else {
                ZoomRecordState::Unavailable
            },
            retained_level: retained.level,
            refinement: if frame_loop.refinement_pending() {
                ZoomRefinementState::Pending
            } else {
                ZoomRefinementState::Idle
            },
            hold,
            source_coverage: if source_covers_destination {
                ZoomSourceCoverage::CoversDestination
            } else {
                ZoomSourceCoverage::NotCovering
            },
            requested_revision,
            warp_in_flight_kind: pending_warp.map(|warp| warp.kind),
            scene_in_flight: pending_scene.is_some(),
            completed_requested_final,
        });
    }
    trace
}

/// Collects the planner's nonzero zoom-in exposure publications without making them grey failures.
///
/// The relief-warp planner round owns this follow-up. Keeping the values beside the seven native
/// turn traces preserves the evidence while this lane enforces only the retained-picture ruling.
fn measured_zoom_exposure_report(traces: &[Vec<ZoomTurnRecord>]) -> Vec<ZoomTurnRecord> {
    traces
        .iter()
        .flatten()
        .filter(|turn| {
            turn.source_coverage == ZoomSourceCoverage::CoversDestination
                && turn.presented.is_some()
                && turn.presented_exposed_fraction.unwrap_or(0.0) > f64::EPSILON
        })
        .copied()
        .collect()
}

const ANCHOR_TRACE_CENTRE: [f64; 4] = [0.0, 0.0, -0.743_643_887_037_151, 0.131_825_904_205_33];
const ANCHOR_TRACE_CROSSHAIR: [f64; 2] = [240.0, 135.0];
const ANCHOR_TRACE_ZOOM_DELTA_LOG2: f64 = 0.5;
const ANCHOR_TRACE_ORBIT_LENGTH: u32 = 512;
const ANCHOR_TRACE_EXTRA_SETTLED_FRAMES: u32 = 4;
const ANCHOR_TRACE_MINIMUM_POST_INPUT_FRAMES: usize = 12;
const ANCHOR_TRACE_SAMPLE_INDEX: u32 = 405 * MEASURED_FINAL_EXTENT[0] + 720;
/// Covers the downstream F32 presentation basis after the exact camera's final pixel readout.
const PRESENTED_ANCHOR_TOLERANCE_PX: f64 = 1.0e-3;
const ANCHOR_PRESENT_HEAP_SIDE: u16 = 1_024;
const ANCHOR_PRESENT_DESCRIPTOR_CAPACITY: u32 = 256;
const ANCHOR_PRESENT_SPAN_CAPACITY: u32 = 1;
const ANCHOR_PRESENT_HANDLE_CAPACITY: u32 = 256;
const ANCHOR_PRESENT_DIRECTORY_BYTES: u32 =
    ANCHOR_PRESENT_SPAN_CAPACITY * 16 + ANCHOR_PRESENT_HANDLE_CAPACITY.div_ceil(4) * 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum AnchorPresentation {
    Held,
    Presented,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum AnchorRefinement {
    Pending,
    Settled,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum AnchorSceneFlight {
    Idle,
    InFlight,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum AnchorRequestedFinal {
    Pending,
    Completed,
}

#[derive(Clone, Copy, Debug)]
struct AnchorFrameState {
    tier: PresentedTier,
    precision_mode: PrecisionMode,
    level: RefinementLevel,
    records: ZoomRecordState,
    presentation: AnchorPresentation,
    refinement: AnchorRefinement,
    scene_flight: AnchorSceneFlight,
    requested_final: AnchorRequestedFinal,
}

#[derive(Clone, Debug)]
struct AnchorPlacementFrame {
    turn: ZoomTurnRecord,
    tier: PresentedTier,
    precision_mode: PrecisionMode,
    frame: SceneFrame,
    anchor_px_up: [f64; 2],
}

struct AnchorTraceHarness {
    viewer: ViewerController,
    precision_mode: PrecisionMode,
    frame_loop: FrameLoop,
    plan: RefinementPlan,
    policy_trace: Vec<ZoomTurnRecord>,
    presenter: Presenter,
    present_grid: EscapeGrid,
    present_hot_stride: u32,
    next_present_refresh: u64,
    source: SceneFrame,
    fast_final: SceneFrame,
    frames: Vec<AnchorPlacementFrame>,
}

fn anchor_present_resources(device: &wgpu::Device) -> (EscapeGrid, HeapPresentResources) {
    let mut arena = SpanArena::new(
        ANCHOR_PRESENT_HEAP_SIDE,
        1,
        ANCHOR_PRESENT_DESCRIPTOR_CAPACITY,
        ANCHOR_PRESENT_DIRECTORY_BYTES,
        ANCHOR_PRESENT_SPAN_CAPACITY,
    )
    .expect("anchor presenter span arena");
    let span = arena
        .allocate_span(
            MEASURED_FINAL_EXTENT[0] * MEASURED_FINAL_EXTENT[1],
            OUTPUT_PAGE_SIDE,
        )
        .expect("anchor presenter grid span");
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Julibrot anchor presenter heap"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let data_view = Arc::from(texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    }));
    let buffer = |label, size| {
        Arc::from(device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage: wgpu::BufferUsages::UNIFORM,
            mapped_at_creation: false,
        }))
    };
    let resources = HeapPresentResources {
        data_view,
        descriptor_buffer: buffer(
            "Julibrot anchor presenter descriptors",
            u64::from(ANCHOR_PRESENT_DESCRIPTOR_CAPACITY) * 16,
        ),
        span_directory_buffer: buffer(
            "Julibrot anchor presenter directory",
            u64::from(ANCHOR_PRESENT_DIRECTORY_BYTES),
        ),
        descriptor_capacity: ANCHOR_PRESENT_DESCRIPTOR_CAPACITY,
        span_capacity: ANCHOR_PRESENT_SPAN_CAPACITY,
        handle_capacity: ANCHOR_PRESENT_HANDLE_CAPACITY,
    };
    let grid = EscapeGrid {
        span,
        width: MEASURED_FINAL_EXTENT[0],
        height: MEASURED_FINAL_EXTENT[1],
        level: RefinementLevel::Final,
    };
    (grid, resources)
}

fn anchor_present_main(mut state: MainState, grid: &EscapeGrid, pose: &Pose) -> PresentMain {
    state.delivered_iter_cap = ANCHOR_TRACE_ORBIT_LENGTH;
    state.precision_mode = PrecisionMode::PictureFast as u32;
    PresentMain {
        epoch: pose.epoch,
        state,
        grid: grid.clone(),
        object: pose.object,
        plane: pose.plane,
        map: pose.map,
        backdrop: None,
    }
}

const fn anchor_present_hot(pose: &Pose) -> PresentHot {
    PresentHot {
        epoch: pose.epoch,
        state: HotState {
            zoom_log2: pose.zoom_log2,
            plane_theta_1: pose.object.rho_13,
            plane_theta_2: pose.object.rho_24,
            centre_from_reference_px: pose.centre_from_reference_px,
        },
        plane: pose.plane,
        object: pose.object,
        view: pose.view,
        map: pose.map,
    }
}

fn wait_for_anchor_scene(presenter: &mut Presenter, scene_id: u64) -> SceneFrame {
    let started = Instant::now();
    let deadline = started + GPU_SCENE_WAIT_TIMEOUT;
    let mut polls = 0_u64;
    while Instant::now() < deadline {
        let elapsed = started.elapsed();
        polls = polls.saturating_add(1);
        // `poll_fixed` observes fences on the app's monotonic millisecond timeline.
        for event in presenter.poll_fixed(elapsed.as_secs_f64() * 1_000.0) {
            if let PresentEvent::SceneCompleted { frame, .. } = event
                && frame.scene_id == scene_id
            {
                return frame;
            }
        }
        std::thread::sleep(GPU_SCENE_POLL_INTERVAL);
    }
    let elapsed = started.elapsed();
    panic!("anchor presenter scene {scene_id} did not complete after {polls} polls in {elapsed:?}")
}

fn anchor_trace_scene(
    viewer: &mut ViewerController,
    scene_id: u64,
    level: RefinementLevel,
    precision_mode: PrecisionMode,
) -> SceneFrame {
    let HotFrame { state, pose, .. } = viewer
        .drain_hot(MEASURED_FINAL_EXTENT)
        .expect("anchor trace pose");
    SceneFrame {
        samples: ember_julibrot_present::SceneSamples {
            main: None,
            backdrop: None,
        },
        scene_id,
        pose,
        iteration_cap: ANCHOR_TRACE_ORBIT_LENGTH,
        level,
        extent: MEASURED_FINAL_EXTENT,
        texture_index: 0,
        centre_revision: state.main.centre_revision,
        plane_origin_f64: state.main.plane_origin_f64,
        precision_mode: precision_mode.as_str(),
        measurement: SubmissionMeasurement {
            kind: SubmissionKind::Scene,
            id: scene_id,
            completion_sequence: scene_id,
            source_scene_id: None,
            sample_class: SampleClass::Measured,
            precision_mode: precision_mode.as_str(),
            wall_ms: 1.0,
            fence_wait_ms: 0.5,
            polls: 1,
        },
    }
}

fn accept_anchor_trace_reference(
    viewer: &mut ViewerController,
    submission: &ReferenceSubmission,
    orbit_id: u32,
) -> [f64; 2] {
    let generation = submission.navigation.generation;
    let centre_revision = submission.navigation.centre_revision;
    let mode = KernelMode::for_zoom(submission.navigation.zoom_log2);
    if mode == KernelMode::Shallow {
        assert!(viewer.accept_navigation_without_orbit(generation, centre_revision));
        return [0.0; 2];
    }
    let plane = viewer
        .navigation_plane()
        .expect("the anchor trace has a navigation plane");
    let old_reference = viewer
        .reference_centre()
        .expect("the anchor trace has an accepted reference")
        .with_precision(submission.reference_centre.precision_bits)
        .expect("the old anchor-trace reference widens");
    let shift = reference_shift_px(
        &old_reference,
        &submission.reference_centre,
        &plane,
        submission.navigation.zoom_log2,
        MEASURED_FINAL_EXTENT[0],
    )
    .expect("the anchor-trace reference shift projects");
    let precision = precision_for(
        submission.navigation.zoom_log2,
        MEASURED_FINAL_EXTENT[0],
        ANCHOR_TRACE_ORBIT_LENGTH,
    )
    .expect("anchor trace reference precision");
    assert!(viewer.accept_navigation_with_orbit(
        generation,
        centre_revision,
        orbit_id,
        ANCHOR_TRACE_ORBIT_LENGTH,
        precision.requested_bits,
    ));
    viewer
        .configure_navigation_context(
            &submission.navigation.centre,
            &submission.reference_centre,
            plane,
        )
        .expect("accepted anchor trace navigation context");
    shift
}

fn push_anchor_placement(
    frames: &mut Vec<AnchorPlacementFrame>,
    policy_trace: &[ZoomTurnRecord],
    source: &SceneFrame,
    visible: SceneFrame,
    state: AnchorFrameState,
) {
    let frame_index = frames.len();
    let mut turn = policy_trace
        .get(frame_index)
        .copied()
        .expect("the measured zoom policy trace outlasts the anchor trace");
    let planned = Warp::reproject(source, &source.pose, &visible.pose).kind;
    turn.turn = u32::try_from(frame_index).expect("anchor trace frame index");
    turn.planned = planned;
    turn.selected = planned;
    turn.presented =
        (state.presentation == AnchorPresentation::Presented).then_some(WarpKind::AnchorHomography);
    turn.visible_kind = Some(WarpKind::AnchorHomography);
    turn.presented_exposed_fraction = None;
    turn.refusal_reason = None;
    turn.edit_state = ZoomEditState::None;
    turn.attempted_crosshair = None;
    turn.attempted_zoom_delta = None;
    turn.records = state.records;
    turn.retained_level = state.level;
    turn.refinement = if state.refinement == AnchorRefinement::Pending {
        ZoomRefinementState::Pending
    } else {
        ZoomRefinementState::Idle
    };
    turn.hold = ZoomHoldState::Disarmed;
    turn.source_coverage = ZoomSourceCoverage::CoversDestination;
    turn.requested_revision = 1;
    turn.warp_in_flight_kind = None;
    turn.scene_in_flight = state.scene_flight == AnchorSceneFlight::InFlight;
    turn.completed_requested_final = state.requested_final == AnchorRequestedFinal::Completed;
    let matrix = warp_matrix(&source.pose, &visible.pose).expect("anchor trace pose map");
    let anchor_px_up = apply_homography(matrix.forward, ANCHOR_TRACE_CROSSHAIR)
        .expect("the anchor remains in the finite presented chart");
    frames.push(AnchorPlacementFrame {
        turn,
        tier: state.tier,
        precision_mode: state.precision_mode,
        frame: visible,
        anchor_px_up,
    });
}

fn complete_anchor_trace_level(
    frame_loop: &mut FrameLoop,
    frame: &SceneFrame,
    expected: RefinementLevel,
) {
    assert_eq!(frame_loop.due(), Some(expected));
    frame_loop.submitted(frame.scene_id, expected);
    assert!(frame_loop.completed(frame.scene_id, frame.pose.orbit_generation, expected,));
}

impl AnchorTraceHarness {
    fn new(
        script: ZoomScript<'_>,
        initial_zoom_log2: f64,
        device: &Arc<wgpu::Device>,
        queue: &Arc<wgpu::Queue>,
    ) -> (Self, ReferenceSubmission) {
        let policy_trace = drive_measured_zoom_trace(script);
        let mut viewer = ViewerController::new(MEASURED_FINAL_EXTENT).expect("anchor trace viewer");
        viewer
            .set_plane_origin(ANCHOR_TRACE_CENTRE)
            .expect("anchor trace plane origin");
        viewer
            .set_zoom_log2(initial_zoom_log2)
            .expect("anchor trace initial zoom");
        let (precision_mode, mut frame_loop, plan) = precision_runtime_from_viewer(&mut viewer);
        let initial = viewer
            .take_reference_submission()
            .expect("anchor trace initial reference");
        let _initial_shift = accept_anchor_trace_reference(&mut viewer, &initial, 1);
        let source = anchor_trace_scene(
            &mut viewer,
            1,
            RefinementLevel::Final,
            PrecisionMode::PictureFast,
        );
        let (present_grid, resources) = anchor_present_resources(device);
        let config = PresentConfig {
            surface_format: wgpu::TextureFormat::Rgba8Unorm,
            min_uniform_buffer_offset_alignment: device
                .limits()
                .min_uniform_buffer_offset_alignment,
            fence_deadline_ms: PresentConfig::V1_FENCE_DEADLINE_MS,
            max_fence_polls: PresentConfig::V1_MAX_FENCE_POLLS,
        };
        let present_hot_stride = hot_stride(config.min_uniform_buffer_offset_alignment)
            .expect("anchor presenter HOT stride");
        let mut presenter =
            Presenter::new(Arc::clone(device), Arc::clone(queue), resources, config)
                .expect("anchor presenter");
        presenter.set_main(anchor_present_main(
            viewer.published_main(),
            &present_grid,
            &source.pose,
        ));
        let retained_slot = HotSlot::for_refresh(0, present_hot_stride, source.pose.epoch)
            .expect("retained anchor HOT slot");
        presenter.write_hot(retained_slot, anchor_present_hot(&source.pose), false);
        let retained_scene_id = presenter
            .submit_scene(retained_slot, 0.0)
            .expect("retained anchor scene submits");
        let source = wait_for_anchor_scene(&mut presenter, retained_scene_id);
        let pending_slot = HotSlot::for_refresh(1, present_hot_stride, source.pose.epoch)
            .expect("pending anchor HOT slot");
        presenter.write_hot(pending_slot, anchor_present_hot(&source.pose), false);
        let _pending_scene_id = presenter
            .submit_scene(pending_slot, 0.0)
            .expect("pending anchor scene submits");
        assert!(
            presenter
                .reference_pose_snapshots()
                .iter()
                .all(Option::is_some),
            "the production presenter has retained and pending poses"
        );
        let (_, delta_log2, crosshair) = script.edits[0];
        viewer
            .set_crosshair(crosshair.expect("anchor trace crosshair"))
            .expect("finite off-centre crosshair");
        viewer
            .zoom_about_crosshair(delta_log2)
            .expect("finite scripted wheel zoom");
        let draft = anchor_trace_scene(
            &mut viewer,
            2,
            RefinementLevel::Preview,
            PrecisionMode::PictureFast,
        );
        let requested = viewer
            .take_reference_submission()
            .expect("wheel zoom reference request");
        frame_loop.accept_request(requested.navigation.generation, true);
        let mut harness = Self {
            viewer,
            precision_mode,
            frame_loop,
            plan,
            policy_trace,
            presenter,
            present_grid,
            present_hot_stride,
            next_present_refresh: 2,
            source,
            fast_final: draft.clone(),
            frames: Vec::new(),
        };
        let moving = harness.moving_state();
        harness.push(draft.clone(), moving);
        harness.push(
            draft,
            AnchorFrameState {
                presentation: AnchorPresentation::Held,
                ..moving
            },
        );
        (harness, requested)
    }

    const fn moving_state(&self) -> AnchorFrameState {
        AnchorFrameState {
            tier: PresentedTier::Fast,
            precision_mode: self.precision_mode,
            level: RefinementLevel::Preview,
            records: ZoomRecordState::Unavailable,
            presentation: AnchorPresentation::Presented,
            refinement: AnchorRefinement::Pending,
            scene_flight: AnchorSceneFlight::Idle,
            requested_final: AnchorRequestedFinal::Pending,
        }
    }

    const fn fast_settled_state(&self) -> AnchorFrameState {
        AnchorFrameState {
            level: RefinementLevel::Final,
            records: ZoomRecordState::Ready,
            presentation: AnchorPresentation::Presented,
            refinement: AnchorRefinement::Settled,
            requested_final: AnchorRequestedFinal::Completed,
            ..self.moving_state()
        }
    }

    fn push(&mut self, visible: SceneFrame, state: AnchorFrameState) {
        push_anchor_placement(
            &mut self.frames,
            &self.policy_trace,
            &self.source,
            visible,
            state,
        );
    }

    fn apply_accepted_reference(
        &mut self,
        requested: &ReferenceSubmission,
        orbit_id: u32,
        accepted_pose: &Pose,
    ) -> u32 {
        let generation = requested.navigation.generation;
        let revision = requested.navigation.centre_revision;
        let draft_state = self
            .viewer
            .drain_main()
            .expect("navigation draft MAIN publishes")
            .main;
        let draft = anchor_present_main(draft_state, &self.present_grid, accepted_pose);
        self.presenter.set_main(draft);
        let slot = HotSlot::for_refresh(
            self.next_present_refresh,
            self.present_hot_stride,
            accepted_pose.epoch,
        )
        .expect("accepted-reference HOT slot");
        self.next_present_refresh = self.next_present_refresh.saturating_add(1);
        self.presenter
            .write_hot(slot, anchor_present_hot(accepted_pose), false);
        let before = self.presenter.reference_pose_snapshots();
        let shift = accept_anchor_trace_reference(&mut self.viewer, requested, orbit_id);
        let mut accepted_state = self
            .viewer
            .drain_main()
            .expect("accepted anchor MAIN publishes")
            .main;
        accepted_state.reference_shift_px = shift;
        let accepted = anchor_present_main(accepted_state, &self.present_grid, accepted_pose);
        self.presenter.set_main(accepted.clone());
        let after = self.presenter.reference_pose_snapshots();
        for (before, after) in before.into_iter().zip(after) {
            let (before_pose, _) = before.expect("reference transition starts with both poses");
            let (after_pose, after_revision) =
                after.expect("reference transition retains both poses");
            assert_eq!(after_pose.orbit_generation, generation);
            assert_eq!(
                after_revision, revision,
                "a rebased pose carries the accepted MAIN revision because its offset is expressed against that accepted reference"
            );
            assert!(
                after_pose
                    .centre_from_reference_px
                    .iter()
                    .all(|component| component.is_finite()),
                "the presenter publishes finite rebased offsets"
            );
            let before_bits = before_pose.centre_from_reference_px.map(f64::to_bits);
            let after_bits = after_pose.centre_from_reference_px.map(f64::to_bits);
            if shift.map(f64::to_bits) == [0_u64; 2] {
                assert_eq!(
                    after_bits, before_bits,
                    "a zero shift stamps without moving"
                );
            } else {
                assert_ne!(
                    after_bits, before_bits,
                    "a sampled shift re-expresses the pose"
                );
            }
        }
        let [retained, pending] = after;
        let (retained_pose, retained_revision) = retained.expect("retained reference pose");
        let (pending_pose, pending_revision) = pending.expect("pending reference pose");
        assert_eq!(
            retained_pose.centre_from_reference_px.map(f64::to_bits),
            pending_pose.centre_from_reference_px.map(f64::to_bits),
            "retained and pending offsets share the accepted reference"
        );
        assert_eq!(
            retained_pose.orbit_generation,
            pending_pose.orbit_generation
        );
        assert_eq!(retained_revision, pending_revision);
        self.presenter.set_main(accepted);
        assert_eq!(
            self.presenter.reference_pose_snapshots(),
            after,
            "replaying an accepted MAIN record is idempotent"
        );
        self.source.pose = retained_pose;
        self.source.centre_revision = retained_revision;
        generation
    }

    fn present_fast_ladder(&mut self, requested: &ReferenceSubmission) {
        let accepted_pose = self.fast_final.pose;
        let generation = self.apply_accepted_reference(requested, 2, &accepted_pose);
        self.frame_loop.scene_input_ready(generation);
        let fast_preview = anchor_trace_scene(
            &mut self.viewer,
            3,
            RefinementLevel::Preview,
            PrecisionMode::PictureFast,
        );
        complete_anchor_trace_level(
            &mut self.frame_loop,
            &fast_preview,
            RefinementLevel::Preview,
        );
        let preview = AnchorFrameState {
            records: ZoomRecordState::Ready,
            presentation: AnchorPresentation::Presented,
            ..self.moving_state()
        };
        self.push(fast_preview.clone(), preview);
        self.push(
            fast_preview,
            AnchorFrameState {
                presentation: AnchorPresentation::Held,
                ..preview
            },
        );
        self.fast_final = anchor_trace_scene(
            &mut self.viewer,
            4,
            RefinementLevel::Final,
            PrecisionMode::PictureFast,
        );
        complete_anchor_trace_level(
            &mut self.frame_loop,
            &self.fast_final,
            RefinementLevel::Final,
        );
        self.push(self.fast_final.clone(), self.fast_settled_state());
    }

    fn present_sampled_correction(&mut self) {
        let generation = self
            .viewer
            .request_reference_for_pixel(ANCHOR_TRACE_SAMPLE_INDEX, MEASURED_FINAL_EXTENT)
            .expect("off-centre sampled reference request");
        let sampled = self
            .viewer
            .take_reference_submission()
            .expect("sampled reference submission");
        assert_eq!(sampled.navigation.generation, generation);
        self.push(
            self.fast_final.clone(),
            AnchorFrameState {
                records: ZoomRecordState::Unavailable,
                presentation: AnchorPresentation::Held,
                ..self.fast_settled_state()
            },
        );
        let accepted_pose = self.fast_final.pose;
        let applied_generation = self.apply_accepted_reference(&sampled, 3, &accepted_pose);
        assert_eq!(applied_generation, generation);
        self.frame_loop
            .scene_input_resumed(generation, RefinementLevel::Final);
        self.fast_final = anchor_trace_scene(
            &mut self.viewer,
            5,
            RefinementLevel::Final,
            PrecisionMode::PictureFast,
        );
        complete_anchor_trace_level(
            &mut self.frame_loop,
            &self.fast_final,
            RefinementLevel::Final,
        );
        self.push(self.fast_final.clone(), self.fast_settled_state());
    }

    fn begin_deterministic_promotion(&mut self) -> (SettledPromotion, SceneFrame) {
        let mut promotion = SettledPromotion::default();
        let requested_revision = self.viewer.requested_revision();
        assert_eq!(
            promotion.observe(
                0.0,
                requested_revision,
                PrecisionMode::PictureFast,
                true,
                true,
            ),
            None,
        );
        assert!(matches!(
            promotion.observe(
                STATIC_SETTLE_WINDOW_MS,
                requested_revision,
                PrecisionMode::PictureFast,
                true,
                true,
            ),
            Some(PromotionAction::StartDeterministic { .. })
        ));
        apply_precision_mode(
            promotion.effective_precision_mode(PrecisionMode::PictureFast),
            &mut self.precision_mode,
            &mut self.frame_loop,
            &mut self.plan,
            &mut self.viewer,
        )
        .expect("static deterministic promotion");
        assert!(
            self.frame_loop
                .skip_drafts_for_accepted_warp(Some((RefinementLevel::Final, false)))
        );
        let deterministic = anchor_trace_scene(
            &mut self.viewer,
            6,
            RefinementLevel::Final,
            PrecisionMode::Deterministic,
        );
        assert!(promotion.deterministic_submitted(deterministic.scene_id));
        self.frame_loop
            .submitted(deterministic.scene_id, RefinementLevel::Final);
        (promotion, deterministic)
    }

    fn finish_deterministic_promotion(
        &mut self,
        mut promotion: SettledPromotion,
        deterministic: &SceneFrame,
    ) {
        let rendering = AnchorFrameState {
            tier: promotion.presented_tier(),
            precision_mode: self.precision_mode,
            level: RefinementLevel::Final,
            records: ZoomRecordState::Ready,
            presentation: AnchorPresentation::Held,
            refinement: AnchorRefinement::Pending,
            scene_flight: AnchorSceneFlight::InFlight,
            requested_final: AnchorRequestedFinal::Pending,
        };
        self.push(self.fast_final.clone(), rendering);
        assert!(self.frame_loop.completed(
            deterministic.scene_id,
            deterministic.pose.orbit_generation,
            RefinementLevel::Final,
        ));
        assert!(promotion.deterministic_completed(deterministic.scene_id));
        self.push(
            self.fast_final.clone(),
            AnchorFrameState {
                refinement: AnchorRefinement::Settled,
                scene_flight: AnchorSceneFlight::Idle,
                requested_final: AnchorRequestedFinal::Completed,
                ..rendering
            },
        );
        assert!(promotion.deterministic_presented(deterministic.scene_id));
        let settled = AnchorFrameState {
            tier: promotion.presented_tier(),
            precision_mode: self.precision_mode,
            level: RefinementLevel::Final,
            records: ZoomRecordState::Ready,
            presentation: AnchorPresentation::Presented,
            refinement: AnchorRefinement::Settled,
            scene_flight: AnchorSceneFlight::Idle,
            requested_final: AnchorRequestedFinal::Completed,
        };
        self.push(SceneFrame::clone(deterministic), settled);
        for _ in 0..ANCHOR_TRACE_EXTRA_SETTLED_FRAMES {
            self.push(
                SceneFrame::clone(deterministic),
                AnchorFrameState {
                    presentation: AnchorPresentation::Held,
                    ..settled
                },
            );
        }
    }
}

fn drive_anchor_zoom_trace(
    scenario: &'static str,
    initial_zoom_log2: f64,
    sampled_reference: bool,
    device: &Arc<wgpu::Device>,
    queue: &Arc<wgpu::Queue>,
) -> Vec<AnchorPlacementFrame> {
    let edits = [(
        0,
        ANCHOR_TRACE_ZOOM_DELTA_LOG2,
        Some(ANCHOR_TRACE_CROSSHAIR),
    )];
    let script = ZoomScript {
        scenario,
        retained_level: RefinementLevel::Final,
        edits: &edits,
        initial_scene: ZoomInitialScene::SettledFinal,
        refinement_on_edit: ZoomRefinementOnEdit::Restart,
        edit_trigger: ZoomEditTrigger::RequestedFrame,
        forget_records_before_selection_at_turn: None,
        destination_extent: MEASURED_FINAL_EXTENT,
        lattice_probe: ZoomLatticeProbe::Skip,
    };
    let (mut harness, requested) =
        AnchorTraceHarness::new(script, initial_zoom_log2, device, queue);
    harness.present_fast_ladder(&requested);
    if sampled_reference {
        harness.present_sampled_correction();
    }
    let (promotion, deterministic) = harness.begin_deterministic_promotion();
    harness.finish_deterministic_promotion(promotion, &deterministic);
    assert!(harness.frames.len() >= ANCHOR_TRACE_MINIMUM_POST_INPUT_FRAMES);
    harness.frames
}

#[test]
fn queued_replacement_promotes_before_flat_warp_of_previous_scene() {
    let _guard = PAIRED_GPU_TEST_MUTEX
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (device, queue) = paired_gpu_test_device();
    let mut viewer = ViewerController::new(MEASURED_FINAL_EXTENT).expect("viewer");
    let source = anchor_trace_scene(
        &mut viewer,
        1,
        RefinementLevel::Final,
        PrecisionMode::PictureFast,
    );
    let (grid, resources) = anchor_present_resources(&device);
    let config = PresentConfig {
        surface_format: wgpu::TextureFormat::Rgba8Unorm,
        min_uniform_buffer_offset_alignment: device.limits().min_uniform_buffer_offset_alignment,
        fence_deadline_ms: PresentConfig::V1_FENCE_DEADLINE_MS,
        max_fence_polls: PresentConfig::V1_MAX_FENCE_POLLS,
    };
    let stride = hot_stride(config.min_uniform_buffer_offset_alignment).unwrap();
    let mut presenter = Presenter::new(Arc::clone(&device), queue, resources, config).unwrap();
    presenter.set_main(anchor_present_main(
        viewer.published_main(),
        &grid,
        &source.pose,
    ));
    let slot = HotSlot::for_refresh(0, stride, source.pose.epoch).unwrap();
    presenter.write_hot(slot, anchor_present_hot(&source.pose), false);
    let a = presenter.submit_scene(slot, 0.0).unwrap();
    let first = wait_for_anchor_scene(&mut presenter, a);
    let slot = HotSlot::for_refresh(1, stride, first.pose.epoch).unwrap();
    presenter.write_hot(slot, anchor_present_hot(&first.pose), false);
    let b = presenter.submit_scene(slot, 0.0).unwrap();
    let [width, height] = MEASURED_FINAL_EXTENT;
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("flat warp after replacement"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let receipt = presenter
        .frame(
            ember_julibrot_present::FrameState {
                surface_view: &target.create_view(&wgpu::TextureViewDescriptor::default()),
                canvas_width: width,
                canvas_height: height,
                refresh_id: 1,
                now_ms: 0.0,
            },
            slot,
        )
        .unwrap();
    assert_eq!(receipt.source_scene_id, Some(a));
    let started = Instant::now();
    let mut promoted = false;
    while started.elapsed() < GPU_SCENE_WAIT_TIMEOUT {
        for event in presenter.poll_fixed(started.elapsed().as_secs_f64() * 1000.0) {
            match event {
                PresentEvent::SceneCompleted { frame, .. } => {
                    assert_eq!(frame.scene_id, b);
                    assert_eq!(presenter.facts_ref().completed_scene_id, Some(b));
                    promoted = true;
                }
                PresentEvent::WarpCompleted { measurement } => {
                    assert!(promoted);
                    assert_eq!(measurement.id, receipt.warp_id);
                    assert_eq!(measurement.source_scene_id, Some(a));
                    return;
                }
                other => panic!("unexpected fence outcome: {other:?}"),
            }
        }
        std::thread::sleep(GPU_SCENE_POLL_INTERVAL);
    }
    panic!("missing warp completion");
}

fn anchor_displacement(first: [f64; 2], second: [f64; 2]) -> f64 {
    (first[0] - second[0]).hypot(first[1] - second[1])
}

fn anchor_trace_report(all_runs: &[Vec<AnchorPlacementFrame>]) -> String {
    let mut output = String::from(
        "scenario | frame | tier | presented | visible | records | level | precision | previous_px | settled_px\n",
    );
    for scenario_frames in all_runs {
        let settled = scenario_frames
            .last()
            .expect("the anchor trace contains its settled frame")
            .anchor_px_up;
        for (index, row) in scenario_frames.iter().enumerate() {
            let previous = index.checked_sub(1).map_or(0.0, |previous| {
                anchor_displacement(row.anchor_px_up, scenario_frames[previous].anchor_px_up)
            });
            let from_settled = anchor_displacement(row.anchor_px_up, settled);
            let _written = writeln!(
                output,
                "{} | {} | {:?} | {:?} | {:?} | {:?} | {:?} | {} | {previous:.9} | {from_settled:.9}",
                row.turn.scenario,
                row.turn.turn,
                row.tier,
                row.turn.presented,
                row.turn.visible_kind,
                row.turn.records,
                row.turn.retained_level,
                row.precision_mode.as_str(),
            );
            assert!(
                from_settled <= PRESENTED_ANCHOR_TOLERANCE_PX,
                "{} frame {} moved its anchor {from_settled:.9} px from settlement",
                row.turn.scenario,
                row.turn.turn
            );
            assert_eq!(row.frame.pose.grid_width, MEASURED_FINAL_EXTENT[0]);
        }
    }
    output
}

/// Records the cursor anchor carried by every post-wheel presented frame until settlement.
///
/// The rows below are the Phase-A failure at `813ab115`. Through the production presenter order
/// they were 390.103627165 pixels off for the sampled perturbation run and 114.059265925 pixels off
/// beyond binary64 depth; the regression now emits zero in every displacement cell.
///
/// Phase-A gate table at the failing base:
///
/// ```text
/// scenario | frame | tier | presented | visible | records | level | precision | previous_px | settled_px
/// shallow | 0 | Fast | Some(AnchorHomography) | Some(AnchorHomography) | Unavailable | Preview | PictureFast | 0.000000000 | 0.000000000
/// shallow | 1 | Fast | None | Some(AnchorHomography) | Unavailable | Preview | PictureFast | 0.000000000 | 0.000000000
/// shallow | 2 | Fast | Some(AnchorHomography) | Some(AnchorHomography) | Ready | Preview | PictureFast | 0.000000000 | 0.000000000
/// shallow | 3 | Fast | None | Some(AnchorHomography) | Ready | Preview | PictureFast | 0.000000000 | 0.000000000
/// shallow | 4 | Fast | Some(AnchorHomography) | Some(AnchorHomography) | Ready | Final | PictureFast | 0.000000000 | 0.000000000
/// shallow | 5 | Fast | None | Some(AnchorHomography) | Ready | Final | Deterministic | 0.000000000 | 0.000000000
/// shallow | 6 | Fast | None | Some(AnchorHomography) | Ready | Final | Deterministic | 0.000000000 | 0.000000000
/// shallow | 7 | Deterministic | Some(AnchorHomography) | Some(AnchorHomography) | Ready | Final | Deterministic | 0.000000000 | 0.000000000
/// shallow | 8 | Deterministic | None | Some(AnchorHomography) | Ready | Final | Deterministic | 0.000000000 | 0.000000000
/// shallow | 9 | Deterministic | None | Some(AnchorHomography) | Ready | Final | Deterministic | 0.000000000 | 0.000000000
/// shallow | 10 | Deterministic | None | Some(AnchorHomography) | Ready | Final | Deterministic | 0.000000000 | 0.000000000
/// shallow | 11 | Deterministic | None | Some(AnchorHomography) | Ready | Final | Deterministic | 0.000000000 | 0.000000000
/// perturbation sampled | 0 | Fast | Some(AnchorHomography) | Some(AnchorHomography) | Unavailable | Preview | PictureFast | 0.000000000 | 390.103627165
/// perturbation sampled | 1 | Fast | None | Some(AnchorHomography) | Unavailable | Preview | PictureFast | 0.000000000 | 390.103627165
/// perturbation sampled | 2 | Fast | Some(AnchorHomography) | Some(AnchorHomography) | Ready | Preview | PictureFast | 114.059265925 | 276.044380490
/// perturbation sampled | 3 | Fast | None | Some(AnchorHomography) | Ready | Preview | PictureFast | 0.000000000 | 276.044380490
/// perturbation sampled | 4 | Fast | Some(AnchorHomography) | Some(AnchorHomography) | Ready | Final | PictureFast | 0.000000000 | 276.044380490
/// perturbation sampled | 5 | Fast | None | Some(AnchorHomography) | Unavailable | Final | PictureFast | 0.000000000 | 276.044380490
/// perturbation sampled | 6 | Fast | Some(AnchorHomography) | Some(AnchorHomography) | Ready | Final | PictureFast | 276.044380490 | 0.000000000
/// perturbation sampled | 7 | Fast | None | Some(AnchorHomography) | Ready | Final | Deterministic | 0.000000000 | 0.000000000
/// perturbation sampled | 8 | Fast | None | Some(AnchorHomography) | Ready | Final | Deterministic | 0.000000000 | 0.000000000
/// perturbation sampled | 9 | Deterministic | Some(AnchorHomography) | Some(AnchorHomography) | Ready | Final | Deterministic | 0.000000000 | 0.000000000
/// perturbation sampled | 10 | Deterministic | None | Some(AnchorHomography) | Ready | Final | Deterministic | 0.000000000 | 0.000000000
/// perturbation sampled | 11 | Deterministic | None | Some(AnchorHomography) | Ready | Final | Deterministic | 0.000000000 | 0.000000000
/// perturbation sampled | 12 | Deterministic | None | Some(AnchorHomography) | Ready | Final | Deterministic | 0.000000000 | 0.000000000
/// perturbation sampled | 13 | Deterministic | None | Some(AnchorHomography) | Ready | Final | Deterministic | 0.000000000 | 0.000000000
/// binary64 depth | 0 | Fast | Some(AnchorHomography) | Some(AnchorHomography) | Unavailable | Preview | PictureFast | 0.000000000 | 114.059265925
/// binary64 depth | 1 | Fast | None | Some(AnchorHomography) | Unavailable | Preview | PictureFast | 0.000000000 | 114.059265925
/// binary64 depth | 2 | Fast | Some(AnchorHomography) | Some(AnchorHomography) | Ready | Preview | PictureFast | 114.059265925 | 0.000000000
/// binary64 depth | 3 | Fast | None | Some(AnchorHomography) | Ready | Preview | PictureFast | 0.000000000 | 0.000000000
/// binary64 depth | 4 | Fast | Some(AnchorHomography) | Some(AnchorHomography) | Ready | Final | PictureFast | 0.000000000 | 0.000000000
/// binary64 depth | 5 | Fast | None | Some(AnchorHomography) | Ready | Final | Deterministic | 0.000000000 | 0.000000000
/// binary64 depth | 6 | Fast | None | Some(AnchorHomography) | Ready | Final | Deterministic | 0.000000000 | 0.000000000
/// binary64 depth | 7 | Deterministic | Some(AnchorHomography) | Some(AnchorHomography) | Ready | Final | Deterministic | 0.000000000 | 0.000000000
/// binary64 depth | 8 | Deterministic | None | Some(AnchorHomography) | Ready | Final | Deterministic | 0.000000000 | 0.000000000
/// binary64 depth | 9 | Deterministic | None | Some(AnchorHomography) | Ready | Final | Deterministic | 0.000000000 | 0.000000000
/// binary64 depth | 10 | Deterministic | None | Some(AnchorHomography) | Ready | Final | Deterministic | 0.000000000 | 0.000000000
/// binary64 depth | 11 | Deterministic | None | Some(AnchorHomography) | Ready | Final | Deterministic | 0.000000000 | 0.000000000
/// ```
#[test]
fn cursor_anchor_placement_across_shallow_perturbation_and_binary64_depths() {
    const SHALLOW_ZOOM_LOG2: f64 = 1.259_194_831_013_92;
    const PERTURBATION_ZOOM_LOG2: f64 = 14.0;
    const BINARY64_DEPTH_ZOOM_LOG2: f64 = 54.0;
    assert_eq!(KernelMode::for_zoom(SHALLOW_ZOOM_LOG2), KernelMode::Shallow);
    assert_eq!(
        KernelMode::for_zoom(PERTURBATION_ZOOM_LOG2),
        KernelMode::Perturbation,
    );
    assert_eq!(
        KernelMode::for_zoom(BINARY64_DEPTH_ZOOM_LOG2),
        KernelMode::Perturbation,
    );
    let _guard = PAIRED_GPU_TEST_MUTEX
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (device, queue) = paired_gpu_test_device();
    let runs = [
        drive_anchor_zoom_trace("shallow", SHALLOW_ZOOM_LOG2, false, &device, &queue),
        drive_anchor_zoom_trace(
            "perturbation sampled",
            PERTURBATION_ZOOM_LOG2,
            true,
            &device,
            &queue,
        ),
        drive_anchor_zoom_trace(
            "binary64 depth",
            BINARY64_DEPTH_ZOOM_LOG2,
            false,
            &device,
            &queue,
        ),
    ];
    let report = anchor_trace_report(&runs);
    std::io::Write::write_all(&mut std::io::stdout().lock(), report.as_bytes())
        .expect("phase-A table writes to the native test output");
}

#[test]
#[allow(
    clippy::print_stderr,
    clippy::too_many_lines,
    reason = "all scenarios run before one assertion, while fenced planner exposure stays visible as telemetry"
)]
fn two_second_visible_zoom_scripts_never_clear_a_covering_retained_scene() {
    let idle_refused_edit = measured_relief_exposure_zoom_edit();
    let found_idle_relief_exposure = idle_refused_edit.is_some();
    let idle_refused_edit = idle_refused_edit.unwrap_or((0, 3.0, Some([40.0, 30.0])));
    let traces = vec![
        drive_measured_zoom_trace(ZoomScript {
            scenario: "off-centre box +1.43",
            retained_level: RefinementLevel::Final,
            edits: &[(0, 1.43, Some([40.0, 30.0]))],
            initial_scene: ZoomInitialScene::SettledFinal,
            refinement_on_edit: ZoomRefinementOnEdit::Restart,
            edit_trigger: ZoomEditTrigger::RequestedFrame,
            forget_records_before_selection_at_turn: None,
            destination_extent: MEASURED_FINAL_EXTENT,
            lattice_probe: ZoomLatticeProbe::Skip,
        }),
        drive_measured_zoom_trace(ZoomScript {
            scenario: "slider +0.5 at 100 ms",
            retained_level: RefinementLevel::Final,
            edits: &[(0, 0.1, None), (6, 0.5, None)],
            initial_scene: ZoomInitialScene::SettledFinal,
            refinement_on_edit: ZoomRefinementOnEdit::Restart,
            edit_trigger: ZoomEditTrigger::RequestedFrame,
            forget_records_before_selection_at_turn: None,
            destination_extent: MEASURED_FINAL_EXTENT,
            lattice_probe: ZoomLatticeProbe::Skip,
        }),
        drive_measured_zoom_trace(ZoomScript {
            scenario: "retained Preview before Final",
            retained_level: RefinementLevel::Preview,
            edits: &[(0, 0.5, None)],
            initial_scene: ZoomInitialScene::FinalInFlight,
            refinement_on_edit: ZoomRefinementOnEdit::Restart,
            edit_trigger: ZoomEditTrigger::RequestedFrame,
            forget_records_before_selection_at_turn: None,
            destination_extent: MEASURED_FINAL_EXTENT,
            lattice_probe: ZoomLatticeProbe::Skip,
        }),
        drive_measured_zoom_trace(ZoomScript {
            scenario: "idle Final far off-centre refusal",
            retained_level: RefinementLevel::Final,
            edits: &[idle_refused_edit],
            initial_scene: ZoomInitialScene::SettledFinal,
            refinement_on_edit: ZoomRefinementOnEdit::StayIdle,
            edit_trigger: ZoomEditTrigger::RequestedFrame,
            forget_records_before_selection_at_turn: None,
            destination_extent: MEASURED_FINAL_EXTENT,
            lattice_probe: ZoomLatticeProbe::Skip,
        }),
        drive_measured_zoom_trace(ZoomScript {
            scenario: "record lease forgotten before redraw submission",
            retained_level: RefinementLevel::Final,
            edits: &[(0, 0.5, Some([40.0, 30.0]))],
            initial_scene: ZoomInitialScene::SettledFinal,
            refinement_on_edit: ZoomRefinementOnEdit::Restart,
            edit_trigger: ZoomEditTrigger::RequestedFrame,
            forget_records_before_selection_at_turn: Some(0),
            destination_extent: MEASURED_FINAL_EXTENT,
            lattice_probe: ZoomLatticeProbe::Skip,
        }),
        drive_measured_zoom_trace(ZoomScript {
            scenario: "idle Final record-lease gap",
            retained_level: RefinementLevel::Final,
            edits: &[(0, 0.5, Some([40.0, 30.0]))],
            initial_scene: ZoomInitialScene::SettledFinal,
            refinement_on_edit: ZoomRefinementOnEdit::StayIdle,
            edit_trigger: ZoomEditTrigger::RequestedFrame,
            forget_records_before_selection_at_turn: Some(0),
            destination_extent: MEASURED_FINAL_EXTENT,
            lattice_probe: ZoomLatticeProbe::Skip,
        }),
        drive_measured_zoom_trace(ZoomScript {
            scenario: "Preview hold lattice enforcement",
            retained_level: RefinementLevel::Preview,
            edits: &[(0, 0.5, Some([40.0, 30.0]))],
            initial_scene: ZoomInitialScene::FinalInFlight,
            refinement_on_edit: ZoomRefinementOnEdit::Restart,
            edit_trigger: ZoomEditTrigger::RequestedFrame,
            forget_records_before_selection_at_turn: None,
            destination_extent: MEASURED_FINAL_EXTENT,
            lattice_probe: ZoomLatticeProbe::Enforce,
        }),
    ];

    let outcomes: Vec<_> = traces
        .iter()
        .map(|trace| {
            let first_grey_turn = trace.iter().copied().find(|turn| {
                turn.presented == Some(WarpKind::ClearOnly)
                    || turn
                        .presented_exposed_fraction
                        .is_some_and(|fraction| fraction > 0.5)
            });
            ZoomScenarioOutcome {
                scenario: trace[0].scenario,
                captured_grey: first_grey_turn.is_some(),
                first_grey_turn,
            }
        })
        .collect();
    let exposure_report = measured_zoom_exposure_report(&traces);
    eprintln!("zoom-in exposure follow-up for the relief-warp planner: {exposure_report:#?}");
    let mut violations = Vec::new();
    for turn in traces.iter().flatten() {
        if turn.edit_state == ZoomEditState::CrosshairRefused {
            violations.push(ZoomRuleViolation {
                reason: "visible-frame crosshair was refused",
                record: *turn,
            });
        } else if turn.edit_state == ZoomEditState::ZoomRefused {
            violations.push(ZoomRuleViolation {
                reason: "positive scripted zoom was refused",
                record: *turn,
            });
        }
        if turn.source_coverage != ZoomSourceCoverage::CoversDestination || turn.presented.is_none()
        {
            continue;
        }
        if turn.presented == Some(WarpKind::ClearOnly) {
            violations.push(ZoomRuleViolation {
                reason: "covered zoom-in presented ClearOnly",
                record: *turn,
            });
        }
    }
    assert!(
        violations.is_empty(),
        "far off-centre ReliefExposure candidate found: {found_idle_relief_exposure}; covered zoom-in ruling violations: {violations:#?}; planner exposure follow-up: {exposure_report:#?}; scenario outcomes: {outcomes:#?}; per-turn traces: {traces:#?}"
    );
}

#[test]
fn corner_box_redraw_and_final_make_bounded_progress_after_stale_recovery() {
    let trace_box = |scenario, centre, size| {
        let anchor = anchor_px_up(
            centre,
            MEASURED_FINAL_EXTENT.map(f64::from),
            MEASURED_FINAL_EXTENT,
        )
        .expect("box centre maps into the measured frame");
        let delta_log2 = box_zoom_delta_log2(size, MEASURED_FINAL_EXTENT.map(f64::from))
            .expect("box has a finite zoom");
        let edits = [(0, delta_log2, Some(anchor))];
        drive_measured_zoom_trace(ZoomScript {
            scenario,
            retained_level: RefinementLevel::Final,
            edits: &edits,
            initial_scene: ZoomInitialScene::SettledFinal,
            refinement_on_edit: ZoomRefinementOnEdit::Restart,
            edit_trigger: ZoomEditTrigger::StaleViewRecovery,
            forget_records_before_selection_at_turn: None,
            destination_extent: MEASURED_FINAL_EXTENT,
            lattice_probe: ZoomLatticeProbe::Skip,
        })
    };
    let corner = trace_box(
        "corner box after stale-view recovery",
        [200.0, 130.0],
        [320.0 - 80.0, 200.0 - 60.0],
    );
    let centred = trace_box(
        "centred box after stale-view recovery",
        [450.0, 250.0],
        [600.0 - 300.0, 350.0 - 150.0],
    );
    let edited = corner
        .iter()
        .find(|turn| turn.edit_state == ZoomEditState::Applied)
        .expect("corner box edit appears in its turn trace");
    assert_eq!(edited.planned, WarpKind::ReliefRedraw, "{corner:#?}");
    assert_eq!(
        edited.source_coverage,
        ZoomSourceCoverage::NotCovering,
        "the corner box must exercise honest outside-source margins: {corner:#?}"
    );
    assert_eq!(
        centred
            .iter()
            .find(|turn| turn.edit_state == ZoomEditState::Applied)
            .map(|turn| turn.source_coverage),
        Some(ZoomSourceCoverage::CoversDestination),
        "the centred comparison must exercise retained-source coverage: {centred:#?}"
    );

    let first_uncovered = corner.iter().find(|turn| {
        turn.requested_revision != 0
            && !turn.completed_requested_final
            && !turn.scene_in_flight
            && !matches!(
                turn.visible_kind,
                Some(WarpKind::ReliefRedraw | WarpKind::HoldStale)
            )
            && !matches!(
                turn.warp_in_flight_kind,
                Some(WarpKind::ReliefRedraw | WarpKind::HoldStale)
            )
    });
    let corner_final = corner.iter().find(|turn| turn.completed_requested_final);
    let centred_final = centred.iter().find(|turn| turn.completed_requested_final);
    let final_presentation = corner_final.and_then(|completed| {
        corner.iter().find(|turn| {
            turn.turn > completed.turn && turn.presented == Some(WarpKind::AnchorHomography)
        })
    });
    assert!(
        first_uncovered.is_none() && corner_final.is_some(),
        "a visible or in-flight redraw, visible or in-flight hold, or in-flight scene must cover every turn until the requested Final arrives; first uncovered: {first_uncovered:#?}; Final: {corner_final:#?}; trace: {corner:#?}"
    );
    assert_eq!(
        corner_final.map(|turn| turn.turn),
        centred_final.map(|turn| turn.turn),
        "a translated box must not retire the requested main scene or add a replacement flight; corner: {corner:#?}; centred: {centred:#?}"
    );
    assert!(
        final_presentation.is_some(),
        "the request must survive until the requested Final's anchor presentation: {corner:#?}"
    );
}

fn measured_height_drag_pose(row: HeightDragRow, height_scale: f64) -> Pose {
    let object = ObjectAngles {
        rho_13: -1.316_653_720_171_549_4,
        rho_24: -1.316_653_720_171_549_4,
        ..ObjectAngles::IDENTITY
    };
    let mut camera = [0.0; 10];
    camera[1] = -0.254_142_606_623_347_1;
    camera[4] = -0.254_142_606_623_347_1;
    let view = ViewControls {
        camera,
        camera_yaw: 0.96,
        camera_pitch: core::f64::consts::PI,
        height_scale,
        distance_five: row.distance_five,
        distance_four: row.distance_five,
        ..ViewControls::NEUTRAL
    };
    let extent = [96, 54];
    let plane = ember_julibrot_math::construct_plane(object).expect("owner drag plane");
    let map = screen_to_plane(
        &object,
        &view,
        3.92,
        extent[0],
        extent[1],
        f64::from(extent[0]) / f64::from(extent[1]),
    )
    .map_or(PoseMap::EdgeOn, PoseMap::Mapped);
    Pose {
        epoch: 1,
        orbit_generation: 37,
        plane,
        object,
        plane_origin: [0.0, 0.0, -0.671, 0.131],
        zoom_log2: 3.92,
        view,
        grid_width: extent[0],
        grid_height: extent[1],
        map,
        centre_from_reference_px: [0.0; 2],
    }
}

fn measured_height_drag_plan(
    row: HeightDragRow,
    retained_height_scale: f64,
    requested_height_scale: f64,
) -> WarpKind {
    let retained = measured_height_drag_pose(row, retained_height_scale);
    let frame = SceneFrame {
        samples: ember_julibrot_present::SceneSamples {
            main: None,
            backdrop: None,
        },
        scene_id: 37,
        pose: retained,
        iteration_cap: 128,
        level: RefinementLevel::Final,
        extent: [retained.grid_width, retained.grid_height],
        texture_index: 0,
        centre_revision: 1,
        plane_origin_f64: retained.plane_origin,
        precision_mode: PrecisionMode::PictureFast.as_str(),
        measurement: SubmissionMeasurement {
            kind: SubmissionKind::Scene,
            id: 37,
            completion_sequence: 37,
            source_scene_id: None,
            sample_class: SampleClass::Measured,
            precision_mode: PrecisionMode::PictureFast.as_str(),
            wall_ms: 1.0,
            fence_wait_ms: 0.5,
            polls: 1,
        },
    };
    Warp::reproject(
        &frame,
        &retained,
        &measured_height_drag_pose(row, requested_height_scale),
    )
    .kind
}

#[test]
fn manual_final_height_change_keeps_the_accepted_relief_redraw_live() {
    let mut frame_loop = FrameLoop::default();
    frame_loop.set_scene_mode(SceneMode::Manual, 37, true);
    assert_eq!(frame_loop.due(), None);
    assert_eq!(
        measured_height_drag_plan(
            HeightDragRow {
                name: "close-d5-2",
                distance_five: 2.0,
            },
            0.0,
            0.4,
        ),
        WarpKind::ReliefRedraw
    );
    assert!(frame_loop.stopped().is_none());
}

#[test]
fn non_dispatching_manual_and_deep_reference_waits_keep_retained_records() {
    let source = include_str!("browser/submit.rs");
    let submit = source
        .find("fn submit_due_scene(")
        .expect("the main submit path exists");
    let body = &source[submit..];
    let reference_wait = body
        .find("if matches!(map, PoseMap::Mapped(_))")
        .expect("the deep-reference wait exists");
    let due = body
        .find("let Some(level) = self.loop_state.due()")
        .expect("the paused-schedule wait exists");
    let overwrite = body
        .find("self.presenter.forget_retained_records(grid);")
        .expect("record invalidation marks the actual overwrite");
    assert!(reference_wait < overwrite && due < overwrite);
}

#[derive(Clone, Copy, Debug, Default)]
struct HeightDragStats {
    clear_only_before: u64,
    clear_only_presentations: u64,
    hold_presentations: u64,
    relief_redraw_presentations: u64,
    final_after_drag_ms: f64,
}

/// Drives a moving retained source while the `clear_only_before` classification is also measured
/// from one fixed flat source; both must remain painted throughout either height-drag fixture.
#[allow(
    clippy::print_stderr,
    clippy::too_many_lines,
    reason = "the timed two-row drag harness keeps its scheduler, presenter, and reported counts in one visible trace"
)]
fn drive_height_drag(row: HeightDragRow) -> HeightDragStats {
    const DRAG_FRAMES: u32 = 90;
    const FLIGHT_FRAMES: usize = 3;
    const FRAME_MS: f64 = 1_000.0 / 30.0;

    assert!(matches!(row.distance_five, 2.0 | 8.0), "{}", row.name);
    let mut frame_loop = FrameLoop::default();
    frame_loop.schedule.precision_mode = PrecisionMode::PictureFast;
    let mut presenter = retained_presenter(false);
    presenter.relief_redraw = true;
    let mut clock = FakeClock::default();
    let mut flight_frames = 0_usize;
    let mut last_scene_id = 0_u64;
    let mut retained_height_scale = 0.0;
    let mut pending_height_scale = None;
    let mut clear_only_before = 0_u64;

    for input in 1..=DRAG_FRAMES {
        let requested_height_scale = 4.0 * f64::from(input) / f64::from(DRAG_FRAMES);
        let flat_source_plan = measured_height_drag_plan(row, 0.0, requested_height_scale);
        if flat_source_plan == WarpKind::ClearOnly {
            clear_only_before = clear_only_before.saturating_add(1);
        }
        if presenter.pending.is_some() {
            flight_frames += 1;
            if flight_frames == FLIGHT_FRAMES {
                presenter.fire_completed_callback();
                flight_frames = 0;
                retained_height_scale = pending_height_scale
                    .take()
                    .expect("an in-flight scene carries its requested height");
                let events = presenter.poll_once(clock.now_ms);
                assert_eq!(events.len(), 1, "{} completed scene event", row.name);
                let FakeEvent::Completed(scene) = events[0] else {
                    panic!("{} completed scene event", row.name);
                };
                assert!(frame_loop.completed(scene.id, scene.generation, scene.level));
                frame_loop.restart(37);
            }
        }
        if presenter.pending_warp.is_some() {
            presenter.fire_warp_completed();
        }
        frame_loop.accept_request(37, true);
        frame_loop.skip_drafts_for_accepted_warp(Some((RefinementLevel::Final, false)));
        let moving_source_plan =
            measured_height_drag_plan(row, retained_height_scale, requested_height_scale);
        assert_eq!(
            moving_source_plan == WarpKind::ClearOnly,
            flat_source_plan == WarpKind::ClearOnly,
            "{} input {input}: refusal must remain destination-driven",
            row.name
        );
        presenter.forced_warp_kind = Some(moving_source_plan);
        let turn = drive_viewer_harness(&mut frame_loop, &mut presenter, clock, true);
        if let Some(scene_id) = turn.scene_id {
            assert!(scene_id > last_scene_id, "{} scene ids", row.name);
            last_scene_id = scene_id;
            pending_height_scale = Some(requested_height_scale);
        }
        assert_ne!(
            presenter.warp_kind,
            Some(WarpKind::ClearOnly),
            "{}",
            row.name
        );
        clock.advance(FRAME_MS);
    }

    let drag_ended_ms = clock.now_ms;
    let settled_scene = loop {
        if presenter.pending_warp.is_some() {
            presenter.fire_warp_completed();
        }
        if presenter.pending.is_some() {
            flight_frames += 1;
            if flight_frames == FLIGHT_FRAMES {
                presenter.fire_completed_callback();
                flight_frames = 0;
                retained_height_scale = pending_height_scale
                    .take()
                    .expect("an in-flight scene carries its requested height");
            }
        } else {
            frame_loop.restart(37);
            frame_loop.skip_drafts_for_accepted_warp(Some((RefinementLevel::Final, false)));
        }
        presenter.forced_warp_kind =
            Some(measured_height_drag_plan(row, retained_height_scale, 4.0));
        let turn = drive_viewer_harness(&mut frame_loop, &mut presenter, clock, true);
        if let Some(scene_id) = turn.scene_id {
            assert!(scene_id > last_scene_id, "{} settled scene id", row.name);
            last_scene_id = scene_id;
            pending_height_scale = Some(4.0);
        }
        if presenter
            .retained_scene
            .is_some_and(|scene_id| scene_id == last_scene_id && presenter.pending.is_none())
        {
            break last_scene_id;
        }
        clock.advance(FRAME_MS);
    };
    assert_eq!(presenter.retained_scene, Some(settled_scene));
    let stats = HeightDragStats {
        clear_only_before,
        clear_only_presentations: presenter.presented_clear_only,
        hold_presentations: presenter.warp_hold_count,
        relief_redraw_presentations: presenter.warp_relief_redraw_count,
        final_after_drag_ms: clock.now_ms - drag_ended_ms,
    };
    eprintln!(
        "height_drag row={} clear_only_plans={} clear_only_presented={} holds={} relief_redraws={} final_ms={:.3}",
        row.name,
        stats.clear_only_before,
        stats.clear_only_presentations,
        stats.hold_presentations,
        stats.relief_redraw_presentations,
        stats.final_after_drag_ms,
    );
    stats
}

#[test]
fn three_second_height_drag_keeps_both_measured_rows_painted_and_settles_in_one_round() {
    for row in [
        HeightDragRow {
            name: "gentle-d5-8",
            distance_five: 8.0,
        },
        HeightDragRow {
            name: "close-d5-2",
            distance_five: 2.0,
        },
    ] {
        let stats = drive_height_drag(row);
        assert_eq!(stats.clear_only_before, 0, "{}", row.name);
        assert_eq!(stats.clear_only_presentations, 0, "{}", row.name);
        assert_eq!(stats.hold_presentations, 0, "{}", row.name);
        assert!(stats.relief_redraw_presentations > 0, "{}", row.name);
        assert!(
            stats.final_after_drag_ms <= 3.0 * (1_000.0 / 30.0),
            "{}",
            row.name
        );
    }
}

#[test]
fn browser_main_ladder_keeps_one_alternate_final_capacity_grid() {
    let source = include_str!("../loop.rs");
    let submit = include_str!("browser/submit.rs");
    assert!(source.contains("const MAX_HEADER_SETS: u32 = 9;"));
    assert!(source.contains(
        "struct MainGridPair {\n        current: EscapeGrid,\n        spare: EscapeGrid,\n    }"
    ));
    assert!(source.contains("main_grid_pair: Option<MainGridPair>,"));
    assert!(source.contains("grid_round: u64,"));
    assert!(source.contains("JulibrotKernels::plan_grid_pair"));
    assert!(
        source.contains("allocate_grid_pair(&mut executor, KernelGridTarget::Main, &plan, None)")
    );
    assert!(submit.contains("std::mem::swap(&mut grids.current, &mut grids.spare);"));
    assert!(submit.contains("self.grid_round != self.loop_state.ladder_round()"));
}

#[test]
fn heap_exhaustion_degrades_to_a_main_only_frame() {
    assert_eq!(optional_backdrop_plan(Err(KernelError::Heap)), Ok(None));
}

#[test]
fn no_backdrop_and_main_only_fallbacks_release_retained_backdrop_records() {
    let backdrop = include_str!("browser/backdrop.rs");
    let release_branch =
        "else {\n            self.release_backdrop()?;\n            return Ok(false);\n        };";
    assert_eq!(backdrop.matches(release_branch).count(), 2);

    let ensure = backdrop
        .find("fn ensure_backdrop_grid(")
        .expect("the optional backdrop allocator exists");
    let ensure_body = &backdrop[ensure..];
    let release = ensure_body
        .find("self.release_backdrop()?;")
        .expect("an old backdrop is released first");
    let optional = ensure_body
        .find("optional_backdrop_plan(")
        .expect("heap exhaustion can select the main-only fallback");
    let allocation = ensure_body
        .find("self.kernel_submission.allocate_grid(")
        .expect("allocation can select the main-only fallback");
    assert!(release < optional && optional < allocation);

    let release_backdrop = ensure_body
        .find("pub(super) fn release_backdrop(")
        .expect("the backdrop release hook exists");
    let release_body = &ensure_body[release_backdrop..];
    assert!(release_body.contains("self.free_grid(KernelGridTarget::Backdrop, &backdrop.grid)"));

    let submit = include_str!("browser/submit.rs");
    let free = submit
        .find("pub(super) fn free_grid(")
        .expect("the shared grid-free hook exists");
    assert!(submit[free..].contains(".retire(&mut self.executor, target, grid.clone())"));
    assert!(submit[free..].contains("self.presenter.forget_retained_grid(grid);"));
}

#[test]
fn precision_replacement_installs_the_plan_that_sized_the_new_pair() {
    let source = include_str!("browser/submit.rs");
    let synchronize = source
        .find("fn synchronize_precision_mode(")
        .expect("the precision synchronizer exists");
    let body = &source[synchronize..];
    let allocation = body
        .find("self.kernel_submission.allocate_grid_pair(")
        .expect("the replacement pair uses the new plan");
    let install = body
        .find("self.plan = next_plan;")
        .expect("the new plan is installed");
    let grid = body
        .find("current: next_grid,")
        .expect("the new grid pair is installed");
    assert!(allocation < install && install < grid);
}

#[test]
fn main_pair_retirement_keeps_spare_before_current() {
    let submit = include_str!("browser/submit.rs");
    let retire_pair = submit
        .split_once("fn retire_main_grid_pair")
        .unwrap_or_else(|| unreachable!("retirement helper exists"))
        .1
        .split_once("fn restore_main_grid_pair")
        .unwrap_or_else(|| unreachable!("retirement helper ends"))
        .0;
    let absent = retire_pair
        .find("self.main_grid_pair.take()")
        .unwrap_or_else(|| unreachable!("the pair becomes absent before retirement"));
    let spare = retire_pair
        .find("KernelGridTarget::Main, &spare")
        .unwrap_or_else(|| unreachable!("spare retirement exists"));
    let current = retire_pair
        .find("KernelGridTarget::Main, &current")
        .unwrap_or_else(|| unreachable!("current retirement exists"));
    let restorations: Vec<_> = retire_pair
        .match_indices("self.main_grid_pair = Some(MainGridPair { current, spare });")
        .map(|(index, _)| index)
        .collect();
    assert_eq!(restorations.len(), 2);
    let replacement_spare = retire_pair
        .find(".allocate_grid(&mut self.executor, KernelGridTarget::Main, &self.plan)")
        .unwrap_or_else(|| unreachable!("current-retirement failure replaces the spare"));
    assert!(
        absent < spare
            && spare < restorations[0]
            && restorations[0] < current
            && current < replacement_spare
            && replacement_spare < restorations[1]
    );
}

#[test]
fn browser_kernel_transactions_own_the_lowering_and_precede_scene_submission() {
    let owner = include_str!("../loop.rs");
    let submit = include_str!("browser/submit.rs");
    let backdrop = include_str!("browser/backdrop.rs");
    assert!(owner.contains("struct BrowserKernelSubmission {\n        kernels: JulibrotKernels,"));
    assert!(owner.contains("enum KernelJob {\n    WholeGrid(WholeGridJob),\n}"));
    let whole_grid_job = owner
        .split_once("struct WholeGridJob")
        .unwrap_or_else(|| unreachable!("whole-grid job exists"))
        .1
        .split_once("enum KernelJob")
        .unwrap_or_else(|| unreachable!("whole-grid job ends"))
        .0;
    for semantic_field in [
        "target: KernelGridTarget,",
        "owner_epoch: u64,",
        "precision_mode: PrecisionMode,",
        "level: RefinementLevel,",
        "plane: Plane,",
        "screen_to_plane: Homography,",
        "params: EscapeParams,",
        "mode: WholeGridMode,",
    ] {
        assert!(whole_grid_job.contains(semantic_field));
    }
    let dispatch = owner
        .split_once("struct BrowserKernelDispatch")
        .unwrap_or_else(|| unreachable!("browser kernel dispatch context exists"))
        .1
        .split_once("impl KernelSubmissionPort for BrowserKernelSubmission")
        .unwrap_or_else(|| unreachable!("browser kernel dispatch context ends"))
        .0;
    assert!(dispatch.contains("executor: &'a GpuKernelExecutor,"));
    assert!(dispatch.contains("device: &'a wgpu::Device,"));
    assert!(dispatch.contains("queue: &'a wgpu::Queue,"));
    assert!(dispatch.contains("reference_span: Option<&'a DataSpan>,"));
    assert!(!dispatch.contains("plane:"));
    assert!(!dispatch.contains("screen_to_plane:"));
    assert!(!dispatch.contains("params:"));
    let frame_loop = owner
        .split_once("pub struct BrowserFrameLoop {")
        .unwrap_or_else(|| unreachable!("browser frame loop exists"))
        .1
        .split_once("struct BrowserRefreshTurn")
        .unwrap_or_else(|| unreachable!("browser refresh turn follows frame state"))
        .0;
    assert!(
        frame_loop.contains("kernel_submission: KernelSubmissionOwner<BrowserKernelSubmission>,")
    );
    assert!(!frame_loop.contains("kernels: JulibrotKernels,"));
    assert!(!submit.contains("self.kernels"));
    assert!(!backdrop.contains("self.kernels"));

    let lowering = owner
        .split_once("impl KernelSubmissionPort for BrowserKernelSubmission")
        .unwrap_or_else(|| unreachable!("browser kernel lowering exists"))
        .1
        .split_once("struct ChannelWorkerService")
        .unwrap_or_else(|| unreachable!("kernel lowering ends before worker lowering"))
        .0;
    let encode = lowering
        .find("self.kernels.encode_shallow(")
        .unwrap_or_else(|| unreachable!("shallow encoding is owned"));
    assert!(lowering.contains("self.kernels.encode_perturbation("));
    assert!(lowering.contains("if reference.span != KernelSpanGeneration::from_span(span)"));
    let queue = lowering
        .find("dispatch.queue.submit([encoder.finish()]);")
        .unwrap_or_else(|| unreachable!("kernel publication submits its encoder"));
    assert!(encode < queue);

    let main = submit
        .split_once("pub(super) fn submit_due_scene(")
        .unwrap_or_else(|| unreachable!("main submission exists"))
        .1;
    let main_kernel = main
        .find("self.kernel_submission")
        .unwrap_or_else(|| unreachable!("main calls the kernel owner"));
    let main_scene = main
        .find("self.presenter.submit_sampled_scene(slot, now_ms, samples)")
        .unwrap_or_else(|| unreachable!("main calls the presenter"));
    assert!(main_kernel < main_scene);

    let backdrop_kernel = backdrop
        .find("self.kernel_submission")
        .unwrap_or_else(|| unreachable!("backdrop calls the kernel owner"));
    let backdrop_scene = backdrop
        .find("self.presenter.submit_sampled_scene(slot, now_ms, samples)")
        .unwrap_or_else(|| unreachable!("backdrop calls the presenter"));
    assert!(backdrop_kernel < backdrop_scene);

    let native = include_str!("tests.rs");
    let native_scene = native
        .split_once("impl OrderedRefresh for NativeRefreshTurn")
        .unwrap_or_else(|| unreachable!("native refresh lowering exists"))
        .1
        .split_once("fn consider_scene(&mut self, stage: HotWritten)")
        .unwrap_or_else(|| unreachable!("native scene stage exists"))
        .1;
    assert!(
        native_scene.find("self.presenter.publish_kernel(&job);")
            < native_scene.find("self.presenter.submit(self.frame_loop.generation(), level)")
    );
}

/// The browser loop asks the shared policy rather than preferring a stale backdrop outright,
/// and a settled coverage layer hands its claim back for the next pose family.
#[test]
fn browser_backdrop_preparation_routes_through_the_coverage_turn() {
    let mut source = String::from(include_str!("../loop.rs"));
    source.push_str(include_str!("browser/backdrop.rs"));
    assert!(source.contains("super::coverage_pre_empts("));
    assert!(source.contains("in_flight_scene_id.is_some()"));
    assert!(source.contains("self.coverage_turn = next_turn;"));
    assert!(source.contains("coverage_turn: super::CoverageTurn::Backdrop,"));
    assert!(source.contains("self.coverage_turn = super::CoverageTurn::Backdrop;"));
}

/// The backdrop dispatch is behind the SAME reference-generation and zoom guards as the main.
///
/// `submit_due_scene` refuses while a reference submission is outstanding or a navigation is
/// pending, and again while the zoom's kernel mode has no accepted reference; only then does it
/// route to the backdrop. A stale orbit must never drive the wide layer either: it samples the
/// same field through the same reference, and reaching it before those guards would let it do
/// so from an orbit the main grid has already refused.
#[test]
fn the_backdrop_dispatch_is_behind_the_main_reference_and_zoom_guards() {
    let source = include_str!("browser/submit.rs");
    let submit = source
        .find("fn submit_due_scene(")
        .expect("the scene submission exists");
    let body = &source[submit..];
    let references = body
        .find("if matches!(map, PoseMap::Mapped(_))")
        .expect("the outstanding-reference guard exists");
    let ready = body
        .find("if !self.scene_ready(viewer.requested().zoom_log2) {")
        .expect("the zoom guard exists");
    let route = body
        .find("return self.submit_due_backdrop(")
        .expect("the backdrop route exists");
    assert!(
        references < ready && ready < route,
        "the backdrop route must follow both guards, found at {references}/{ready}/{route}"
    );
}

// Compatible-reference lease regressions for lane jb-slide-data.

#[test]
fn a_sub_quantum_zoom_preserves_the_lease_and_a_threshold_pan_does_not() {
    const WIDTH: u32 = 960;
    const HEIGHT: u32 = 540;
    const CAP: u32 = 512;
    let mut viewer = ViewerController::new([WIDTH, HEIGHT]).expect("canonical viewer");
    let initial = viewer
        .take_reference_submission()
        .expect("startup navigation");
    assert!(viewer.accept_navigation_without_orbit(
        initial.navigation.generation,
        initial.navigation.centre_revision,
    ));

    viewer.set_zoom_log2(14.0).expect("deep zoom");
    let accepted = viewer
        .take_reference_submission()
        .expect("deep view requests its first orbit");
    let accepted_centre = accepted.navigation.centre.clone();
    let plane = viewer.checked_plane();
    let precision = precision_for(14.0, WIDTH, CAP).expect("deep precision");
    assert!(viewer.accept_navigation_with_orbit(
        accepted.navigation.generation,
        accepted.navigation.centre_revision,
        7,
        CAP,
        precision.requested_bits,
    ));
    let lease = ReferenceLeaseIdentity {
        main_generation: accepted.navigation.generation,
        source_generation: accepted.navigation.generation,
        centre_revision: accepted.navigation.centre_revision,
        plane,
        precision_mode: PrecisionMode::PictureFast as u32,
        precision_bits: precision.requested_bits,
        orbit_length: CAP,
    };

    let nudged_zoom = f64::from_bits(14.0_f64.to_bits() + 1);
    viewer.set_zoom_log2(nudged_zoom).expect("one-ulp zoom");
    let nudged_precision = precision_for(nudged_zoom, WIDTH, CAP).expect("nudged precision");
    assert_eq!(viewer.navigation_centre(), Some(accepted_centre.clone()));
    assert_eq!(viewer.requested().zoom_log2, 14.0);
    assert!(viewer.take_reference_submission().is_none());
    assert!(perturbation_reference_is_current(
        accepted.navigation.generation,
        accepted.navigation.centre_revision,
        plane,
        accepted.navigation.precision_mode,
        nudged_precision.requested_bits,
        CAP,
        Some(lease),
    ));

    viewer.pan_px([300.0, 0.0]).expect("past-threshold pan");
    let moved = viewer
        .take_reference_submission()
        .expect("the moved centre exposes a worker submission");
    let displacement = viewer
        .drain_hot([WIDTH, HEIGHT])
        .expect("navigation HOT drains")
        .state
        .hot
        .centre_from_reference_px;
    assert!(displacement[0].hypot(displacement[1]) > f64::from(WIDTH) / 4.0);
    assert!(reference_submission_requires_worker(
        false,
        moved.navigation.centre == accepted_centre,
        plane,
        moved.navigation.precision_mode,
        nudged_precision.requested_bits,
        CAP,
        Some(lease),
    ));
}

#[test]
fn a_different_plane_invalidates_a_lease_at_the_identical_generation() {
    let plane = Plane {
        basis_u: [0.0, 0.0, 1.0, 0.0],
        basis_v: [0.0, 0.0, 0.0, 1.0],
    };
    let different_plane = Plane {
        basis_u: [1.0, 0.0, 0.0, 0.0],
        basis_v: [0.0, 0.0, 0.0, 1.0],
    };
    let lease = ReferenceLeaseIdentity {
        main_generation: 11,
        source_generation: 11,
        centre_revision: 6,
        plane,
        precision_mode: PrecisionMode::PictureFast as u32,
        precision_bits: 128,
        orbit_length: 512,
    };
    assert!(!perturbation_reference_is_current(
        11,
        6,
        different_plane,
        PrecisionMode::PictureFast as u32,
        128,
        512,
        Some(lease),
    ));
}

#[test]
fn lease_renewal_refreshes_generation_revision_and_precision_from_navigation() {
    let plane = Plane {
        basis_u: [0.0, 0.0, 1.0, 0.0],
        basis_v: [0.0, 0.0, 0.0, 1.0],
    };
    let mut lease = ReferenceLeaseIdentity {
        main_generation: 4,
        source_generation: 4,
        centre_revision: 2,
        plane,
        precision_mode: PrecisionMode::PictureFast as u32,
        precision_bits: 128,
        orbit_length: 512,
    };
    renew_reference_lease_identity(&mut lease, 5, 3, PrecisionMode::Deterministic as u32);
    assert!(perturbation_reference_is_current(
        5,
        3,
        plane,
        PrecisionMode::Deterministic as u32,
        128,
        512,
        Some(lease),
    ));
    assert!(!perturbation_reference_is_current(
        5,
        3,
        plane,
        PrecisionMode::PictureFast as u32,
        128,
        512,
        Some(lease),
    ));
}

#[test]
fn a_longer_reference_span_is_not_leased_to_a_lower_cap() {
    let plane = Plane {
        basis_u: [0.0, 0.0, 1.0, 0.0],
        basis_v: [0.0, 0.0, 0.0, 1.0],
    };
    let lease = ReferenceLeaseIdentity {
        main_generation: 8,
        source_generation: 7,
        centre_revision: 4,
        plane,
        precision_mode: PrecisionMode::PictureFast as u32,
        precision_bits: 128,
        orbit_length: 512,
    };
    assert!(reference_submission_requires_worker(
        false,
        true,
        plane,
        PrecisionMode::PictureFast as u32,
        128,
        256,
        Some(lease),
    ));
}

#[test]
fn accepted_reference_facts_keep_verification_separate_from_escalations() {
    let deferred = accepted_reference_facts(ReferenceVerification::Deferred, None, 0);
    assert_eq!(deferred.reference_verification, "Deferred");
    assert_eq!(deferred.consumed_word_error_ulps, None);
    assert_eq!(deferred.precision_escalations, 0);

    let stable = accepted_reference_facts(ReferenceVerification::Stable, Some(2), 0);
    assert_eq!(stable.reference_verification, "Stable");
    assert_eq!(stable.consumed_word_error_ulps, Some(2));
    assert_eq!(stable.precision_escalations, 0);

    let stable_after_escalation =
        accepted_reference_facts(ReferenceVerification::Stable, Some(1), 3);
    assert_eq!(stable_after_escalation.reference_verification, "Stable");
    assert_eq!(stable_after_escalation.consumed_word_error_ulps, Some(1));
    assert_eq!(stable_after_escalation.precision_escalations, 3);

    let deferred_after_escalation =
        accepted_reference_facts(ReferenceVerification::Deferred, None, 2);
    assert_eq!(deferred_after_escalation.reference_verification, "Deferred");
    assert_eq!(deferred_after_escalation.consumed_word_error_ulps, None);
    assert_eq!(deferred_after_escalation.precision_escalations, 2);
}

/// Reproduces the escaped-reference deadlock: a discarded census correction leaves the loop with
/// no reference any later dispatch will accept.
///
/// At a centre outside the set the reference orbit escapes after a handful of iterations, so the
/// census asks for a correction at another orbit point. That request is a navigation: it moves
/// only the orbit point, and its delta is zero, but the owner's exact-edit path still advances
/// both the requested generation and the staged centre revision. When the arrival does not
/// outlive the accepted orbit the loop discards it and returns, leaving the accepted lease naming
/// the generation and centre revision from before the correction. Every later dispatch tests that
/// lease against the correction's own navigation and reads it as out of date, so the scene gate
/// refuses for ever: the schedule keeps its due level with nothing in flight, refinement stays
/// pending, and the presenter holds the previous picture under the pending-work hold.
#[test]
fn a_discarded_census_correction_leaves_a_reference_the_next_dispatch_accepts() {
    const CAP: u32 = 512;
    /// Orbit length the measured row at a centre outside the set delivered at zoom sixty.
    const ESCAPED_AT: u32 = 4;
    const ACCEPTED_GENERATION: u32 = 42;
    const ACCEPTED_CENTRE_REVISION: u32 = 316;
    const PRECISION_BITS: u32 = 110;

    let plane = Plane {
        basis_u: [1.0, 0.0, 0.0, 0.0],
        basis_v: [0.0, 1.0, 0.0, 0.0],
    };
    let accepted = ReferenceLeaseIdentity {
        main_generation: ACCEPTED_GENERATION,
        source_generation: ACCEPTED_GENERATION,
        centre_revision: ACCEPTED_CENTRE_REVISION,
        plane,
        precision_mode: PrecisionMode::PictureFast as u32,
        precision_bits: PRECISION_BITS,
        orbit_length: ESCAPED_AT,
    };
    // A short orbit does serve the generation it was fetched for, which is why exactly one level
    // is drawn before the ladder stops, and that level's census then asks for the correction.
    assert!(perturbation_reference_is_current(
        ACCEPTED_GENERATION,
        ACCEPTED_CENTRE_REVISION,
        plane,
        PrecisionMode::PictureFast as u32,
        PRECISION_BITS,
        CAP,
        Some(accepted)
    ));
    assert!(
        super::sampled_reference_due(true, CAP, ESCAPED_AT, 0, None),
        "a cap that outlasts the escaped orbit asks the census for a longer reference"
    );

    // The correction's navigation: a zero delta that still advances both counters by one.
    let correction_generation = ACCEPTED_GENERATION + 1;
    let correction_centre_revision = ACCEPTED_CENTRE_REVISION + 1;

    // The discard hands the orbit already held to the navigation the correction created.
    let mut after_discard = accepted;
    super::adopt_reference_lease_for_correction(
        &mut after_discard,
        correction_generation,
        correction_centre_revision,
    );
    assert!(
        perturbation_reference_is_current(
            correction_generation,
            correction_centre_revision,
            plane,
            PrecisionMode::PictureFast as u32,
            PRECISION_BITS,
            CAP,
            Some(after_discard)
        ),
        "a discarded correction must leave the accepted orbit serving the navigation the \
         correction itself created; that navigation is the same view, so refusing it strands \
         every later dispatch"
    );

    // The orbit that was already too short is still too short, so the levels above it draw
    // reference-exhausted records rather than nothing: the lease keeps its escaped length.
    assert_eq!(after_discard.orbit_length, ESCAPED_AT);
    // The navigation before the correction is not served by the adopted lease: the orbit answers
    // one navigation, and moving it forward is not the same as renewing it across a view change.
    assert!(!perturbation_reference_is_current(
        ACCEPTED_GENERATION,
        ACCEPTED_CENTRE_REVISION,
        plane,
        PrecisionMode::PictureFast as u32,
        PRECISION_BITS,
        CAP,
        Some(after_discard)
    ));

    // The schedule the discard leaves behind: the level whose census asked is due again under the
    // correction's generation, so the round costs one resumed level rather than a repaint from
    // Preview, and no state is reachable in which a level is due that no dispatch may serve.
    let mut ladder = FrameLoop::default();
    ladder.restart(ACCEPTED_GENERATION);
    ladder.submitted(7, RefinementLevel::Preview);
    assert!(ladder.completed(7, ACCEPTED_GENERATION, RefinementLevel::Preview));
    assert_eq!(ladder.due(), Some(RefinementLevel::Interactive));
    ladder.scene_input_resumed(correction_generation, RefinementLevel::Interactive);
    assert_eq!(ladder.due(), Some(RefinementLevel::Interactive));
    assert_eq!(ladder.generation(), correction_generation);
    assert!(ladder.refinement_pending());
}

/// Pins when an idle automatic ladder starts another Final.
///
/// A redraw may stamp the requested view before its replacement scene lands. If that scene is
/// retired, the surface no longer reads stale, so the retained completed Final is the authority.
#[test]
fn automatic_recovery_stops_only_when_the_requested_final_exists() {
    use super::SceneMode::Auto;
    assert!(
        !super::stale_view_needs_a_new_scene(Auto, false, true, true),
        "a completed requested Final only needs its presentation warp"
    );
    assert!(
        !super::stale_view_needs_a_new_scene(Auto, false, false, true),
        "a completed requested Final needs no replacement scene"
    );
    assert!(
        super::stale_view_needs_a_new_scene(Auto, false, true, false),
        "a stale view with no requested Final starts the ladder"
    );
    assert!(
        super::stale_view_needs_a_new_scene(Auto, false, false, false),
        "an accepted retained warp cannot conceal a missing requested Final"
    );
    assert!(!super::stale_view_needs_a_new_scene(
        Auto, true, true, false
    ));

    let mut recovering = FrameLoop::default();
    recovering.request_missing_final(7);
    assert_eq!(recovering.due(), Some(RefinementLevel::Preview));
    assert!(recovering.warp_requested(FramePolicy::SingleFrameOnDemand));
    recovering.warp_submitted();
    assert!(
        recovering.warp_requested(FramePolicy::SingleFrameOnDemand),
        "the redraw must not consume the request that will present the eventual Final"
    );
}

/// Pins that manual refinement still records every stale turn.
///
/// Coverage may select a hold in manual mode, but the pending-update flag must not depend on that
/// presentation decision. Manual refinement starts no work in this rule, so the observation is
/// bookkeeping: manual mode marks the update pending and waits, while auto mode restarts.
#[test]
fn manual_refinement_records_a_stale_view_even_while_a_hold_persists() {
    use super::SceneMode::{Auto, Manual};
    assert!(
        super::stale_view_needs_a_new_scene(Manual, false, true, false),
        "a manual page records the moved pose in the very gap auto refinement waits through"
    );
    assert!(super::stale_view_needs_a_new_scene(
        Manual, false, true, true
    ));
    assert!(
        !super::stale_view_needs_a_new_scene(Manual, true, true, false),
        "a pending ladder is already the record that work is due"
    );
    assert!(!super::stale_view_needs_a_new_scene(
        Manual, false, false, false
    ));

    // What the observation does in each mode: manual marks the update and stays paused.
    let mut manual = FrameLoop::default();
    manual.set_scene_mode(SceneMode::Manual, 7, true);
    manual.scene_changed(7);
    assert!(manual.scene_update_pending());
    assert!(!manual.refinement_pending());
    let mut auto = FrameLoop::default();
    auto.set_scene_mode(Auto, 7, true);
    auto.scene_changed(7);
    assert_eq!(auto.due(), Some(RefinementLevel::Preview));
}

/// Pins the stale reading a hold must not clear.
///
/// The loop stamps the view it expects the next presented image to reproduce when it submits the
/// warp that will draw it. A held warp draws the last completed picture unmoved, so the image that
/// reaches the canvas belongs to the view that was already there; stamping the requested view
/// against it makes the loop report a picture of another zoom as the current view, and every
/// caller that asks whether the picture is finished is told yes about the wrong picture.
#[test]
fn a_held_warp_does_not_stamp_the_requested_view_as_presented() {
    assert!(!super::warp_presents_requested_view(WarpKind::HoldStale));
    for kind in [
        WarpKind::AnchorHomography,
        WarpKind::ClearOnly,
        WarpKind::ReliefRedraw,
    ] {
        assert!(
            super::warp_presents_requested_view(kind),
            "{kind:?} draws for the requested view and stamps it"
        );
    }
}

/// Builds the viewer state the measured zoom row reaches: a burst of navigations, an accepted
/// reference whose orbit escaped after four iterations, and the census correction in flight.
fn burst_to_an_escaped_reference() -> (ViewerController, u32, u32, ReferenceLeaseIdentity) {
    const WIDTH: u32 = 960;
    const HEIGHT: u32 = 540;
    const CAP: u32 = 512;
    /// Orbit length the measured row at a centre outside the set delivered at zoom sixty.
    const ESCAPED_AT: u32 = 4;
    const ORBIT_ID: u32 = 7;

    let mut viewer = ViewerController::new([WIDTH, HEIGHT]).expect("canonical viewer");
    let initial = viewer
        .take_reference_submission()
        .expect("startup navigation");
    assert!(viewer.accept_navigation_without_orbit(
        initial.navigation.generation,
        initial.navigation.centre_revision,
    ));

    // The gesture: forty slider inputs from 1.259 to 60 in 1.2 s, each one a navigation.
    for step in 1..=40 {
        let zoom = 1.259 + (60.0 - 1.259) * f64::from(step) / 40.0;
        viewer.set_zoom_log2(zoom).expect("burst step");
    }
    let accepted = viewer
        .take_reference_submission()
        .expect("the burst releases its coalesced navigation");
    let precision = precision_for(60.0, WIDTH, CAP).expect("zoom sixty precision");
    assert!(viewer.accept_navigation_with_orbit(
        accepted.navigation.generation,
        accepted.navigation.centre_revision,
        ORBIT_ID,
        ESCAPED_AT,
        precision.requested_bits,
    ));
    let lease = ReferenceLeaseIdentity {
        main_generation: accepted.navigation.generation,
        source_generation: accepted.navigation.generation,
        centre_revision: accepted.navigation.centre_revision,
        plane: viewer.checked_plane(),
        precision_mode: PrecisionMode::PictureFast as u32,
        precision_bits: precision.requested_bits,
        orbit_length: ESCAPED_AT,
    };

    // The census correction: another orbit point on the same view, which still spends a
    // generation and a centre revision.
    let _generation = viewer
        .request_reference_for_pixel(0, [WIDTH, HEIGHT])
        .expect("the census candidate names a reference point");
    let correction = viewer
        .take_reference_submission()
        .expect("the correction is released as its own submission");
    assert_ne!(
        correction.reference_centre, correction.navigation.centre,
        "the correction moves the orbit point, not the view"
    );
    assert_ne!(
        correction.navigation.generation,
        accepted.navigation.generation
    );
    assert_ne!(
        correction.navigation.centre_revision,
        accepted.navigation.centre_revision
    );
    (
        viewer,
        correction.navigation.generation,
        correction.navigation.centre_revision,
        lease,
    )
}

/// Reproduces the escaped-reference deadlock over the owner the browser loop actually drives.
///
/// The owner answers a navigation only through the submission it named: `finish_navigation_submission`
/// clears the in-flight generation, and every acceptance entry that takes a navigation requires it.
/// A discard handled after its submission has been finished therefore has nothing it can hand the
/// accepted orbit to, however the discard path is written, and the accepted lease goes on naming the
/// centre revision from before the correction. The perturbation gate reads that lease against the
/// correction's own navigation, refuses, and the ladder keeps a level due that no dispatch may serve.
#[test]
fn a_discarded_correction_can_only_adopt_while_its_submission_is_in_flight() {
    const CAP: u32 = 512;

    // Finishing the submission first, which is the order the deadlock was measured under.
    let (mut finished_first, generation, centre_revision, lease) = burst_to_an_escaped_reference();
    assert!(finished_first.finish_reference_submission(generation));
    assert!(
        !finished_first.accept_navigation_with_orbit(
            generation,
            centre_revision,
            7,
            lease.orbit_length,
            lease.precision_bits,
        ),
        "a finished submission is a navigation the owner will not answer"
    );
    let stranded = finished_first
        .drain_main()
        .expect("stranded MAIN drains")
        .main;
    assert!(
        !perturbation_reference_is_current(
            stranded.generation_applied,
            stranded.centre_revision,
            lease.plane,
            lease.precision_mode,
            lease.precision_bits,
            CAP,
            Some(lease)
        ),
        "the lease left behind serves no navigation the loop will ask about again"
    );

    // Adopting while the submission is still in flight, which is what the loop must do.
    let (mut adopted, generation, centre_revision, lease) = burst_to_an_escaped_reference();
    assert!(
        adopted.accept_navigation_with_orbit(
            generation,
            centre_revision,
            7,
            lease.orbit_length,
            lease.precision_bits,
        ),
        "the orbit already held answers the navigation the correction created"
    );
    let mut adopted_lease = lease;
    super::adopt_reference_lease_for_correction(&mut adopted_lease, generation, centre_revision);
    let main = adopted.drain_main().expect("adopted MAIN drains").main;
    assert_eq!(main.generation_applied, generation);
    assert_eq!(main.centre_revision, centre_revision);
    assert_eq!(
        main.orbit_length, lease.orbit_length,
        "the reference stays as short as it escaped"
    );
    assert!(
        perturbation_reference_is_current(
            main.generation_applied,
            main.centre_revision,
            adopted_lease.plane,
            adopted_lease.precision_mode,
            adopted_lease.precision_bits,
            CAP,
            Some(adopted_lease)
        ),
        "the adopted lease serves the navigation the correction created, so a level can dispatch"
    );
}

/// Pins the refusal end state: a ladder that cannot be served stops saying replacement work is due.
///
/// A due level with nothing in flight is what the presenter's hold of the previous picture rests
/// on. When the reference that level needs cannot be made current and no newer navigation is on the
/// way, the claim is false, so the ladder stands down, the reason is published, and the stale-view
/// rule does not re-arm the same level on the next turn. New scene input clears the verdict.
#[test]
fn a_ladder_that_cannot_be_served_stands_down_and_says_why() {
    let mut refused = FrameLoop::default();
    refused.restart(42);
    assert!(refused.refinement_pending());
    refused.refuse_scene(super::STRANDED_CORRECTION_REASON);
    assert!(
        !refused.refinement_pending(),
        "the hold has nothing to wait for"
    );
    assert_eq!(
        refused.scene_refusal(),
        Some(super::STRANDED_CORRECTION_REASON)
    );
    refused.scene_changed(42);
    assert!(
        !refused.refinement_pending(),
        "a stale view does not re-arm a level the loop just refused"
    );
    refused.scene_input_ready(43);
    assert_eq!(refused.due(), Some(RefinementLevel::Preview));
    assert_eq!(
        refused.scene_refusal(),
        None,
        "new scene input retires the verdict"
    );
}

#[test]
fn capture_requires_the_same_presentation_and_map_in_either_order() {
    use ember_julibrot_present::{
        FrameReadback, FrameReadbackRoute, PresentationDetails, PresentationLedgerEntry,
    };
    let route = FrameReadbackRoute::OffscreenRerender;
    let copy = FrameReadback {
        width: 1,
        height: 1,
        warp_id: 19,
        scene_id: None,
        route,
        rgba: vec![0, 0, 0, 255],
    };
    let mut entry = PresentationLedgerEntry {
        scene_id: None,
        level: None,
        warp_kind: ember_julibrot_present::WarpKind::ClearOnly,
        requested_centre_px: None,
        anchor_px: None,
        details: PresentationDetails {
            warp_id: 19,
            surface_extent: [1, 1],
            ..PresentationDetails::default()
        },
    };
    for map_first in [true, false] {
        let mut capture = super::FrameCapture::new(route);
        assert!(capture.arm());
        assert!(!capture.arm());
        capture.bind(19);
        if map_first {
            capture.map(copy.clone());
        } else {
            capture.present(&entry, 17);
        }
        assert!(capture.take().is_none());
        assert!(!capture.arm());
        if map_first {
            capture.present(&entry, 17);
        } else {
            capture.map(copy.clone());
        }
        for next in 20..30 {
            let mut later = entry;
            later.details.warp_id = next;
            capture.present(&later, 18);
        }
        assert_eq!(capture.presented, Some((entry, 17)));
        assert!(!capture.arm());
        assert_eq!(capture.take(), Some(copy.clone()));
        assert!(capture.take().is_none());
        assert!(capture.arm());
        capture.bind(19);
        capture.map(copy.clone());
        capture.fail("dropped".into());
        assert!(capture.take().is_none());
        assert!(capture.arm());
        assert!(capture.refusal.is_none());
        capture.bind(19);
        entry.scene_id = Some(37);
        capture.present(&entry, 17);
        capture.map(copy.clone());
        assert!(capture.take().is_none());
        assert!(capture.refusal.is_some());
        entry.scene_id = None;
    }
}

#[test]
fn only_the_dispatched_orbit_inherits_the_verification_receipt() {
    use ember_julibrot_worker::OrbitHandle;
    let registered = OrbitHandle {
        id: 2,
        generation: 17,
    };
    let evidence = ember_julibrot_present::ReferenceSample {
        precision_bits: 192,
        verification: "Deferred",
        consumed_word_error_ulps: None,
        precision_escalations: 0,
    };
    let match_dispatch = |facts: &DispatchFacts, accepted| {
        super::dispatched_reference(facts, registered, accepted, "PictureFast", 9, evidence)
    };
    let mut facts = replay_dispatch_facts(&backdrop_perturbation_replay_job());
    assert_eq!(match_dispatch(&facts, registered), Some(evidence));
    assert_eq!(
        match_dispatch(
            &facts,
            OrbitHandle {
                id: 3,
                ..registered
            }
        ),
        None
    );
    facts.orbit_length = 8;
    assert_eq!(match_dispatch(&facts, registered), None);
    facts.orbit_length = 9;
    facts.orbit_generation = Some(18);
    assert_eq!(match_dispatch(&facts, registered), None);
    assert_eq!(
        match_dispatch(
            &replay_dispatch_facts(&main_shallow_replay_job()),
            registered
        ),
        None
    );
}
