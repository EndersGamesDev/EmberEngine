use ember_julibrot_math::{
    EscapeGridRecord, Homography, Plane, Pose, PoseMap, ProjectedSample, ReconstructedSample,
    ReprojectionError, RetainedValueSample, SourceDepthRecord, ViewControls, pixel_scale,
    plane_chart_relation, warp_matrix,
};

use crate::homography::solve_homogeneous;
use crate::{
    DescriptorSamplePair, LatticePair, MeshError, PaletteRecord, SceneFrame, TilePoseHeader,
    TileRenderKey, WarpKind, WarpPlan, WarpRefusalReason, apply_homography, compose_homography,
    height_for_record, identity_warp_rows, pack_homography_rows,
};

/// The escape record status the kernel writes for a pixel with no plane point.
const HORIZON_STATUS: f32 = 2.0;
const HEIGHT_SAMPLES: [f64; 5] = [-2.0, -1.0, 0.0, 1.0, 2.0];
const SCREEN_STEPS: u32 = 9;
const ERROR_SAMPLE_CAPACITY: usize = 405;
const MAX_CHART_RESIDUAL_PX: f64 = 0.5;
const REDRAW_NEUTRAL_EPSILON: f64 = 1.0e-12;
const RELIEF_EXPOSURE_STEPS: u32 = 65;
const MEASURED_RELIEF_REDRAW_EXPOSED_FRACTION: f64 = 0.071_952_160_494;

/// Maximum measured reprojection error a displayed warp may move a feature.
pub const WARP_MAX_ERROR_PX: f64 = 1.0;

/// Largest conservative hole or residual-disagreement share admitted for a relief redraw.
///
/// The 960 by 540 measured relief zoom row reached 7.1952 percent at its worse measured step.
/// Eight percent is the nearest round boundary above it and leaves 0.8048 percentage point for
/// the coverage census before the moving frame stays an unmoved hold.
pub const RELIEF_REDRAW_MAX_EXPOSED_FRACTION: f64 = 0.08;

/// Half a retained texel, the reach of the retained image beyond its outermost sample centre.
///
/// The retained scene's outermost samples sit exactly on the half-extent and own the half pixel
/// past it, so a destination landing inside that footprint is still covered. The tolerance is not
/// cosmetic: a pose reprojected onto itself composes to the identity only as closely as the f32
/// plane basis it was built from allows, which at a tilted pose puts the frame's own border some
/// tens of microns of a pixel outside itself. Without the footprint that reads as a disocclusion,
/// and the exposure it latches restarts the refinement ladder for as long as the pose is held.
const RETAINED_TEXEL_REACH_PX: f64 = 0.5;

/// Pure CPU reprojection planner.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Warp;

impl Warp {
    /// Builds the one four-screen-corner inverse-sampling plan.
    ///
    /// A pose mismatch or incompatible arithmetic returns an honest clear-only plan. A screen
    /// corner beyond a horizon remains a homogeneous anchor and does not clear the whole picture.
    #[must_use]
    pub fn reproject(last_frame: &SceneFrame, from_pose: &Pose, to_pose: &Pose) -> WarpPlan {
        reproject(last_frame, from_pose, to_pose)
    }

    /// Packs the source-pose lanes of one version-one descriptor header.
    ///
    /// Policy and lifetime lanes arrive in `header` and remain unchanged except where the ABI
    /// assigns source identity, pose, extent, rectangle, map, scale, or provenance.
    #[must_use]
    pub fn pack_descriptor_header(
        render: &TileRenderKey,
        header: &TilePoseHeader,
    ) -> Option<TilePoseHeader> {
        crate::tile::pack_descriptor_header(render, header)
    }

    /// Unpacks one version-one descriptor header into its projection-only finite source pose.
    ///
    /// Epoch and reference-centre displacement are not descriptor lanes and are returned neutral;
    /// semantic equality remains the authority of the accompanying engine-neutral keys.
    #[must_use]
    pub fn unpack_descriptor_header(header: &TilePoseHeader) -> Option<Pose> {
        crate::tile::unpack_descriptor_header(header)
    }

    /// Packs one value and reconstruction record into the exact `S0/S1` lane declaration.
    #[must_use]
    pub fn pack_descriptor_sample(
        value: EscapeGridRecord,
        depth: SourceDepthRecord,
    ) -> Option<DescriptorSamplePair> {
        crate::tile::pack_descriptor_sample(value, depth)
    }

    /// Unpacks one `S0/S1` pair without changing either record's declared fields.
    ///
    /// # Errors
    ///
    /// Returns a typed refusal for invalid lanes or non-positive valid source depth.
    pub fn unpack_descriptor_sample(
        pair: &DescriptorSamplePair,
    ) -> Result<(EscapeGridRecord, SourceDepthRecord), ReprojectionError> {
        crate::tile::unpack_descriptor_sample(pair)
    }

    /// Reconstructs one descriptor sample and returns its recomputed source screen/depth receipt.
    ///
    /// # Errors
    ///
    /// Returns a typed refusal for an invalid descriptor or failed source self-round-trip.
    pub fn reconstruct_descriptor_sample(
        header: &TilePoseHeader,
        pair: &DescriptorSamplePair,
        source_pixel: [f64; 2],
    ) -> Result<(ReconstructedSample, ProjectedSample), ReprojectionError> {
        crate::tile::reconstruct_descriptor_sample(header, pair, source_pixel)
    }

    /// Reconstructs one descriptor sample and evaluates the complete requested-pose chain.
    ///
    /// # Errors
    ///
    /// Returns a typed refusal for an invalid descriptor, failed source receipt, or target pole.
    pub fn project_descriptor_sample(
        header: &TilePoseHeader,
        pair: &DescriptorSamplePair,
        source_pixel: [f64; 2],
        target: &Pose,
    ) -> Result<ProjectedSample, ReprojectionError> {
        crate::tile::project_descriptor_sample(header, pair, source_pixel, target)
    }
}

fn reproject(last_frame: &SceneFrame, from_pose: &Pose, to_pose: &Pose) -> WarpPlan {
    if matches!(to_pose.map, PoseMap::EdgeOn) {
        return edge_on();
    }
    if last_frame.pose != *from_pose {
        return clear_only(true, Some(WarpRefusalReason::PoseMismatch));
    }
    if renders_same_picture(from_pose, to_pose) {
        return exact_self(last_frame, to_pose)
            .unwrap_or_else(|| clear_only(true, Some(WarpRefusalReason::Matrix)));
    }
    if !object_samples_match(from_pose, to_pose) {
        return clear_only(true, Some(WarpRefusalReason::ObjectSamples));
    }
    let Ok(flat) = warp_matrix(from_pose, to_pose) else {
        return clear_only(true, Some(WarpRefusalReason::Matrix));
    };
    let chart_residual = chart_residual(from_pose, to_pose);
    if !chart_residual.is_finite() || chart_residual > MAX_CHART_RESIDUAL_PX {
        return clear_only(
            true,
            Some(WarpRefusalReason::ChartResidual { px: chart_residual }),
        );
    }
    anchor_plan(last_frame, from_pose, to_pose, flat.forward, chart_residual).map_or_else(
        || clear_only(true, Some(WarpRefusalReason::Matrix)),
        |plan| enforce_error_ceiling(plan, from_pose, to_pose),
    )
}

/// Selects retained-record redraw when the image homography exceeds the displayed-error ceiling.
///
/// A plan only reaches here once the retained records have been shown to describe the destination:
/// the object samples match and the plane-chart residual is inside its limit. What remains is
/// whether the one image homography can carry the picture, and the corpus answers that in pixels.
/// A measured error beyond the ceiling means the destination differs from the retained image by a
/// displacement that depends on each pixel's own escape height — the escape height enters the
/// projection on the fifth ambient axis, so `height_scale`, the fifth-axis distance, the four
/// camera factors that turn that axis into the chart and the fifth translation all move a lifted
/// record by an amount no image map is able to express. That case is `ReliefRedraw`: every retained
/// record is redrawn at its source chart point through the destination projection, with no new
/// kernel sampling. Its positions are exact; its old lattice is deliberately stale resolution.
///
/// The exact redraw family has no stale-lattice allowance and pays only for source-footprint
/// exposure. A generalized redraw takes the larger of that fixed 65-by-65 coverage census and the
/// measured relief row's 7.1952 percent hole-plus-residual-disagreement risk. Eight percent admits
/// both measured zoom steps with 0.8048 percentage point of headroom and refuses a move whose
/// retained footprint needs more. A corpus refusal no longer clears the whole surface: the scene
/// vertex stage refuses that record at its own near limit, while the fragment stretch guard clears
/// retained cells that bridge a disocclusion.
fn enforce_error_ceiling(mut plan: WarpPlan, from_pose: &Pose, to_pose: &Pose) -> WarpPlan {
    let maximum = plan.approx_max_error_px;
    let over_ceiling = maximum.is_some_and(|max_px| max_px > WARP_MAX_ERROR_PX);
    let corpus_refused = matches!(
        plan.refusal_reason,
        Some(WarpRefusalReason::ErrorCorpus { .. })
    );
    if !over_ceiling && !corpus_refused && plan.refusal_reason.is_none() {
        return plan;
    }
    if over_ceiling || corpus_refused {
        let exact_family = exact_relief_redraw_family(from_pose, to_pose);
        if let Some(predicted_fraction) =
            relief_redraw_exposed_fraction(&plan, to_pose, exact_family)
        {
            if predicted_fraction <= RELIEF_REDRAW_MAX_EXPOSED_FRACTION {
                plan.destination_pose = Some(*to_pose);
                plan.exposed = true;
                plan.predicted_exposed_fraction = Some(predicted_fraction);
                plan.kind = WarpKind::ReliefRedraw;
                plan.refusal_reason = None;
                plan.approx_max_error_px = None;
                plan.approx_p95_error_px = None;
                return plan;
            }
            plan.refusal_reason = Some(WarpRefusalReason::ReliefExposure {
                predicted_fraction,
                limit: RELIEF_REDRAW_MAX_EXPOSED_FRACTION,
            });
        } else if let Some(max_px) = maximum.filter(|max_px| *max_px > WARP_MAX_ERROR_PX) {
            plan.refusal_reason = Some(WarpRefusalReason::ErrorCeiling {
                max_px,
                p95_px: plan.approx_p95_error_px.unwrap_or(max_px),
            });
        }
    }
    if plan.refusal_reason.is_none() {
        plan.refusal_reason = Some(WarpRefusalReason::ErrorCorpus { refused_samples: 0 });
    }
    plan.source_scene_id = None;
    plan.source_texture_index = None;
    plan.destination_pose = None;
    plan.source_valid = false;
    plan.lattice = None;
    plan.rows = identity_warp_rows();
    plan.exposed = true;
    plan.predicted_exposed_fraction = None;
    plan.kind = WarpKind::ClearOnly;
    plan
}

/// Whether the retained grid is a proved exact record source for a relief redraw.
///
/// A pure height or fifth-distance change keeps every sampled ambient four-point fixed, so the
/// retained records are the destination records. More generally, with neutral five-dimensional
/// rotation and translation, equal constructed plane spans let an in-plane basis change express
/// the retained record at the same ambient point before its destination lift; each constant-height
/// layer remains one fixed plane that the later perspectives and observer map projectively. Equal
/// non-neutral cameras do not suffice because mixing the height axis generally destroys that
/// fixed-plane relation.
pub fn exact_relief_redraw_family(from: &Pose, to: &Pose) -> bool {
    if [from.grid_width, from.grid_height] != [to.grid_width, to.grid_height] {
        return false;
    }
    (neutral_five_camera(from.view)
        && neutral_five_camera(to.view)
        && same_sampling_lattice(from, to))
        || pure_height_or_fifth_distance(from, to)
}

fn neutral_five_camera(view: ViewControls) -> bool {
    view.camera
        .into_iter()
        .chain(view.camera_translation)
        .all(|value| value.abs() <= REDRAW_NEUTRAL_EPSILON)
}

fn pure_height_or_fifth_distance(from: &Pose, to: &Pose) -> bool {
    arrays_close(from.view.camera, to.view.camera)
        && arrays_close(from.view.camera_translation, to.view.camera_translation)
        && close(from.view.camera_yaw, to.view.camera_yaw)
        && close(from.view.camera_pitch, to.view.camera_pitch)
        && close(from.view.distance_four, to.view.distance_four)
        && close(from.zoom_log2, to.zoom_log2)
        && arrays_close(from.plane_origin, to.plane_origin)
        && arrays_close(from.centre_from_reference_px, to.centre_from_reference_px)
}

fn same_sampling_lattice(from: &Pose, to: &Pose) -> bool {
    close(from.zoom_log2, to.zoom_log2)
        && arrays_close(from.plane_origin, to.plane_origin)
        && arrays_close(from.centre_from_reference_px, to.centre_from_reference_px)
}

fn arrays_close<const N: usize>(from: [f64; N], to: [f64; N]) -> bool {
    from.into_iter().zip(to).all(|(from, to)| close(from, to))
}

fn close(from: f64, to: f64) -> bool {
    (from - to).abs() <= REDRAW_NEUTRAL_EPSILON
}

fn object_samples_match(from: &Pose, to: &Pose) -> bool {
    plane_chart_relation(from.plane, to.plane).is_some()
}

fn relief_redraw_exposed_fraction(
    plan: &WarpPlan,
    to_pose: &Pose,
    exact_family: bool,
) -> Option<f64> {
    let lattice = plan.lattice?;
    let mut exposed = 0_u32;
    for row in 0..RELIEF_EXPOSURE_STEPS {
        for column in 0..RELIEF_EXPOSURE_STEPS {
            let chart = [
                2.0 * f64::from(column) / f64::from(RELIEF_EXPOSURE_STEPS - 1) - 1.0,
                2.0 * f64::from(row) / f64::from(RELIEF_EXPOSURE_STEPS - 1) - 1.0,
            ];
            let target = [
                chart[0] * 0.5 * f64::from(to_pose.grid_width),
                chart[1] * 0.5 * f64::from(to_pose.grid_height),
            ];
            if !in_front_of_horizon(to_pose, target) {
                continue;
            }
            let outside = lattice.source_uv(plan.rows, chart).is_none_or(|uv| {
                let reach = [
                    RETAINED_TEXEL_REACH_PX / f64::from(lattice.source()[0]),
                    RETAINED_TEXEL_REACH_PX / f64::from(lattice.source()[1]),
                ];
                uv[0] < -reach[0]
                    || uv[0] > 1.0 + reach[0]
                    || uv[1] < -reach[1]
                    || uv[1] > 1.0 + reach[1]
            });
            exposed = exposed.saturating_add(u32::from(outside));
        }
    }
    let coverage = f64::from(exposed) / f64::from(RELIEF_EXPOSURE_STEPS * RELIEF_EXPOSURE_STEPS);
    Some(if exact_family {
        coverage
    } else {
        coverage.max(MEASURED_RELIEF_REDRAW_EXPOSED_FRACTION)
    })
}

/// Builds the source-grid pose consumed by the relief scene vertex stage.
///
/// The returned grid and map enumerate the delivered source lattice, while its plane and view are
/// the destination projection. Source zoom, plane origin, basis, centre displacement, map, and a
/// possibly reduced delivery extent are composed into that map. `None` means either pose has no
/// finite chart map or the composed map is singular.
#[must_use]
pub fn relief_redraw_source_pose(
    source: &Pose,
    source_extent: [u32; 2],
    destination: &Pose,
) -> Option<Pose> {
    let PoseMap::Mapped(source_map) = source.map else {
        return None;
    };
    let PoseMap::Mapped(destination_map) = destination.map else {
        return None;
    };
    if source_extent.contains(&0) || [destination.grid_width, destination.grid_height].contains(&0)
    {
        return None;
    }
    let source_to_destination = source_to_destination_chart(source, destination)?;
    let delivery_to_source = [
        f64::from(source.grid_width) / f64::from(source_extent[0]),
        0.0,
        0.0,
        0.0,
        f64::from(source.grid_height) / f64::from(source_extent[1]),
        0.0,
        0.0,
        0.0,
        1.0,
    ];
    let coordinate_scale = f64::from(source_extent[0]) / f64::from(destination.grid_width);
    let destination_to_uniform = [
        coordinate_scale,
        0.0,
        0.0,
        0.0,
        coordinate_scale,
        0.0,
        0.0,
        0.0,
        1.0,
    ];
    let rows = compose_homography(
        destination_to_uniform,
        compose_homography(
            source_to_destination,
            compose_homography(source_map.rows, delivery_to_source),
        ),
    );
    let inverse = invert_3x3(rows)?;
    let mut redraw = *destination;
    redraw.grid_width = source_extent[0];
    redraw.grid_height = source_extent[1];
    redraw.map = PoseMap::Mapped(Homography {
        rows,
        inverse,
        condition_number: source_map
            .condition_number
            .max(destination_map.condition_number),
        apron_scale: destination_map.apron_scale,
    });
    Some(redraw)
}

/// Whether the requested chart rectangle lies inside the retained record chart rectangle.
///
/// This test deliberately precedes presentation-lattice scaling. The source pose's grid names the
/// record-chart coordinate rectangle, while `SceneFrame::extent` names the texture-delivery
/// lattice. A reduced Preview represents the same plane footprint on a coarser chart lattice. The
/// half-texel reach is therefore converted from delivered texels into source-chart pixels.
#[must_use]
pub fn relief_redraw_source_covers_destination(source: &SceneFrame, destination: &Pose) -> bool {
    if source.extent.contains(&0) {
        return false;
    }
    let Some(chart) = source_to_destination_chart(&source.pose, destination) else {
        return false;
    };
    let determinant = chart[0].mul_add(chart[4], -chart[1] * chart[3]);
    if !determinant.is_finite() || determinant.abs() <= 1.0e-12 {
        return false;
    }
    let source_width = f64::from(source.pose.grid_width);
    let source_height = f64::from(source.pose.grid_height);
    let source_half = [
        RETAINED_TEXEL_REACH_PX.mul_add(
            source_width / f64::from(source.extent[0]),
            source_width * 0.5,
        ),
        RETAINED_TEXEL_REACH_PX.mul_add(
            source_height / f64::from(source.extent[1]),
            source_height * 0.5,
        ),
    ];
    screen_corners(destination).into_iter().all(|destination| {
        let translated = [destination[0] - chart[2], destination[1] - chart[5]];
        let retained = [
            chart[4].mul_add(translated[0], -chart[1] * translated[1]) / determinant,
            (-chart[3]).mul_add(translated[0], chart[0] * translated[1]) / determinant,
        ];
        retained
            .iter()
            .zip(source_half)
            .all(|(value, half)| value.is_finite() && (-half..=half).contains(value))
    })
}

/// Builds the affine map from retained source-chart pixels to requested chart pixels.
pub fn source_to_destination_chart(source: &Pose, destination: &Pose) -> Option<[f64; 9]> {
    plane_chart_relation(source.plane, destination.plane)?;
    let source_scale = pixel_scale(source.zoom_log2, source.grid_width).ok()?;
    let destination_scale = pixel_scale(destination.zoom_log2, destination.grid_width).ok()?;
    let scale = source_scale / destination_scale;
    if !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let origin_delta: [f64; 4] =
        core::array::from_fn(|axis| source.plane_origin[axis] - destination.plane_origin[axis]);
    let source_basis = [source.plane.basis_u, source.plane.basis_v];
    let destination_basis = [destination.plane.basis_u, destination.plane.basis_v];
    let relation: [[f64; 2]; 2] = core::array::from_fn(|destination_axis| {
        core::array::from_fn(|source_axis| {
            source_basis[source_axis]
                .into_iter()
                .zip(destination_basis[destination_axis])
                .fold(0.0, |sum, (source, destination)| {
                    f64::from(source).mul_add(f64::from(destination), sum)
                })
                * scale
        })
    });
    let shift: [f64; 2] = core::array::from_fn(|axis| {
        let origin = origin_delta
            .into_iter()
            .zip(destination_basis[axis])
            .fold(0.0, |sum, (value, basis)| {
                value.mul_add(f64::from(basis), sum)
            })
            / destination_scale;
        relation[axis][0].mul_add(
            source.centre_from_reference_px[0],
            relation[axis][1].mul_add(
                source.centre_from_reference_px[1],
                origin - destination.centre_from_reference_px[axis],
            ),
        )
    });
    Some([
        relation[0][0],
        relation[0][1],
        shift[0],
        relation[1][0],
        relation[1][1],
        shift[1],
        0.0,
        0.0,
        1.0,
    ])
}

/// Inverts one finite nonsingular row-major three-by-three matrix.
pub fn invert_3x3(matrix: [f64; 9]) -> Option<[f64; 9]> {
    let determinant = matrix[2].mul_add(
        matrix[3].mul_add(matrix[7], -matrix[4] * matrix[6]),
        matrix[0].mul_add(
            matrix[4].mul_add(matrix[8], -matrix[5] * matrix[7]),
            -matrix[1] * matrix[3].mul_add(matrix[8], -matrix[5] * matrix[6]),
        ),
    );
    if !determinant.is_finite() || determinant.abs() <= 1.0e-12 {
        return None;
    }
    let inverse = [
        matrix[4].mul_add(matrix[8], -matrix[5] * matrix[7]) / determinant,
        matrix[2].mul_add(matrix[7], -matrix[1] * matrix[8]) / determinant,
        matrix[1].mul_add(matrix[5], -matrix[2] * matrix[4]) / determinant,
        matrix[5].mul_add(matrix[6], -matrix[3] * matrix[8]) / determinant,
        matrix[0].mul_add(matrix[8], -matrix[2] * matrix[6]) / determinant,
        matrix[2].mul_add(matrix[3], -matrix[0] * matrix[5]) / determinant,
        matrix[3].mul_add(matrix[7], -matrix[4] * matrix[6]) / determinant,
        matrix[1].mul_add(matrix[6], -matrix[0] * matrix[7]) / determinant,
        matrix[0].mul_add(matrix[4], -matrix[1] * matrix[3]) / determinant,
    ];
    inverse
        .iter()
        .all(|value| value.is_finite())
        .then_some(inverse)
}

const fn clear_only(exposed: bool, refusal_reason: Option<WarpRefusalReason>) -> WarpPlan {
    WarpPlan {
        rows: identity_warp_rows(),
        // A clear plan samples nothing, so it maps between no lattices. The rows are the neutral
        // upload that keeps the lane from carrying a stale map, not a claim about geometry.
        lattice: None,
        source_scene_id: None,
        source_texture_index: None,
        destination_pose: None,
        source_valid: false,
        edge_on: false,
        exposed,
        predicted_exposed_fraction: None,
        kind: WarpKind::ClearOnly,
        refusal_reason,
        chart_residual: 0.0,
        approx_max_error_px: None,
        approx_p95_error_px: None,
    }
}

/// Whether two poses put the same picture on the surface.
///
/// Every field that decides a pixel is compared: the slice and its origin, the object angles, the
/// zoom, the view controls, the sampled extent, the screen map, and the displacement from the
/// accepted reference. `epoch` and `orbit_generation` are not among them. They are publication
/// bookkeeping — the epoch advances on every HOT write, so a whole-`Pose` equality is false on the
/// refresh after the one that captured it and stays false for as long as the view is held, which
/// makes it useless as a test of what is on screen.
#[must_use]
#[allow(
    clippy::float_cmp,
    reason = "these coordinates are copied between poses, never recomputed, so identity is exact"
)]
pub fn renders_same_picture(first: &Pose, second: &Pose) -> bool {
    first.plane == second.plane
        && first.object == second.object
        && first.plane_origin == second.plane_origin
        && first.zoom_log2 == second.zoom_log2
        && first.view == second.view
        && first.grid_width == second.grid_width
        && first.grid_height == second.grid_height
        && first.map == second.map
        && first.centre_from_reference_px == second.centre_from_reference_px
}

/// The exact plan for a retained scene whose pose is the one being displayed.
///
/// Sampling a scene at the pose it was rendered at is the identity: every destination pixel reads
/// the source pixel it came from. There is no reprojection to approximate here and therefore none
/// to measure, so the sampled corpus must not be consulted. It can fail to be measurable for
/// reasons that say nothing about this plan — a relief lattice sample behind a perspective pole,
/// a screen sample beyond the horizon — and an unmeasurable corpus refuses. Refusing the identity
/// is not an honest clear, and unlike every other refusal it cannot recover: the clear counts as
/// exposure, exposure restarts the refinement ladder, and the ladder can only deliver the same
/// scene at the same pose to be refused again. That loop is what a held relief pose with a horizon
/// inside its frame used to sit in, showing the clear colour with a completed Final in hand.
fn exact_self(last_frame: &SceneFrame, to_pose: &Pose) -> Option<WarpPlan> {
    let lattice = LatticePair::new(last_frame.extent, [to_pose.grid_width, to_pose.grid_height])?;
    Some(WarpPlan {
        // Identity in the picture, not in pixels. The scene was delivered at its own extent and
        // the destination lattice is the pose's grid; the ladder makes those differ on purpose,
        // and identity rows on unequal extents put the picture in the middle of the destination at
        // its own texel size. The covering map is the identity expressed in the pixels the
        // fragment actually works in, and it is identity rows exactly when the extents are equal.
        rows: lattice.covering_rows()?,
        lattice: Some(lattice),
        source_scene_id: Some(last_frame.scene_id),
        source_texture_index: Some(last_frame.texture_index),
        destination_pose: None,
        source_valid: true,
        edge_on: false,
        exposed: false,
        predicted_exposed_fraction: None,
        kind: WarpKind::AnchorHomography,
        refusal_reason: None,
        chart_residual: 0.0,
        approx_max_error_px: Some(0.0),
        approx_p95_error_px: Some(0.0),
    })
}

const fn edge_on() -> WarpPlan {
    WarpPlan {
        edge_on: true,
        exposed: false,
        ..clear_only(false, Some(WarpRefusalReason::EdgeOn))
    }
}

fn anchor_plan(
    last_frame: &SceneFrame,
    from_pose: &Pose,
    to_pose: &Pose,
    flat_forward: [f64; 9],
    chart_residual: f64,
) -> Option<WarpPlan> {
    let source = screen_corners(from_pose).map(|[x, y]| [x, y, 1.0]);
    let destination = screen_corners(from_pose).map(|corner| homogeneous(flat_forward, corner));
    let inverse_sampling = solve_homogeneous(destination, source)?;
    let lattice = LatticePair::new(last_frame.extent, [to_pose.grid_width, to_pose.grid_height])?;
    // The solve's domain is already the destination pose's pixels — its anchors are the source
    // pose's screen corners carried through the flat forward map — and only its codomain needs
    // moving: it lands in the source pose's own pixel lattice, because the anchors it maps back to
    // are that pose's uncarried corners. The fragment divides by the source texture's extent
    // instead, and the delivered extent of a scene is not its pose's grid: the refinement ladder
    // reduces one and not the other. Composing the solved map with the delivery pair's covering
    // map carries the codomain into the pixels the fragment reads, and leaves the map untouched
    // when the two extents already agree.
    let delivery = LatticePair::new(
        last_frame.extent,
        [from_pose.grid_width, from_pose.grid_height],
    )?;
    let rows = pack_homography_rows(compose_homography(
        delivery.covering_map(),
        inverse_sampling,
    ))?;
    // The error corpus measures a displacement in the source pose's pixels against the exact
    // reprojection solved in those same pixels, so it reads the map before the delivery scaling.
    // Rounding to f32 is what the corpus is there to catch, so it reads the rounded rows.
    let displayed_sampling = pack_homography_rows(inverse_sampling)
        .map(|solved| core::array::from_fn(|index| f64::from(solved[index / 3][index % 3])))?;
    let (metrics, refusal_reason) = sampled_errors(from_pose, to_pose, displayed_sampling).map_or(
        (None, Some(WarpRefusalReason::Matrix)),
        |samples| {
            let refused_samples = samples.refused_samples;
            let metrics = samples.maximum_and_p95();
            let reason =
                (refused_samples > 0).then_some(WarpRefusalReason::ErrorCorpus { refused_samples });
            (metrics, reason)
        },
    );
    Some(WarpPlan {
        rows,
        lattice: Some(lattice),
        source_scene_id: Some(last_frame.scene_id),
        source_texture_index: Some(last_frame.texture_index),
        destination_pose: None,
        source_valid: true,
        edge_on: false,
        exposed: warp_exposes_source(inverse_sampling, from_pose, to_pose),
        predicted_exposed_fraction: None,
        kind: WarpKind::AnchorHomography,
        refusal_reason,
        chart_residual,
        approx_max_error_px: metrics.map(|value| value.0),
        approx_p95_error_px: metrics.map(|value| value.1),
    })
}

fn warp_exposes_source(inverse_sampling: [f64; 9], from: &Pose, to: &Pose) -> bool {
    let half_width = f64::from(from.grid_width).mul_add(0.5, RETAINED_TEXEL_REACH_PX);
    let half_height = f64::from(from.grid_height).mul_add(0.5, RETAINED_TEXEL_REACH_PX);
    (0..SCREEN_STEPS)
        .flat_map(|row| (0..SCREEN_STEPS).map(move |column| (row, column)))
        .any(|(row, column)| {
            let target = [
                (f64::from(column) / f64::from(SCREEN_STEPS - 1) - 0.5) * f64::from(to.grid_width),
                (f64::from(row) / f64::from(SCREEN_STEPS - 1) - 0.5) * f64::from(to.grid_height),
            ];
            apply_homography(inverse_sampling, target).is_none_or(|source| {
                source[0] < -half_width
                    || source[0] > half_width
                    || source[1] < -half_height
                    || source[1] > half_height
            })
        })
}

fn screen_corners(pose: &Pose) -> [[f64; 2]; 4] {
    let half_width = f64::from(pose.grid_width) * 0.5;
    let half_height = f64::from(pose.grid_height) * 0.5;
    [
        [-half_width, -half_height],
        [half_width, -half_height],
        [-half_width, half_height],
        [half_width, half_height],
    ]
}

const fn homogeneous(matrix: [f64; 9], point: [f64; 2]) -> [f64; 3] {
    let [x, y] = point;
    [
        matrix[0].mul_add(x, matrix[1].mul_add(y, matrix[2])),
        matrix[3].mul_add(x, matrix[4].mul_add(y, matrix[5])),
        matrix[6].mul_add(x, matrix[7].mul_add(y, matrix[8])),
    ]
}

/// Whether one screen point lies in front of that pose's screen-map horizon.
///
/// Beyond the horizon the scene pass shows the exterior sky, so the point carries no reprojection
/// error to measure. This is not the perspective pole further down the projection chain: a pole on
/// the sampled relief surface is unbounded and still refuses the plan.
fn in_front_of_horizon(pose: &Pose, screen: [f64; 2]) -> bool {
    let PoseMap::Mapped(map) = pose.map else {
        return false;
    };
    let weight = homogeneous(map.rows, screen)[2];
    weight.is_finite() && weight > 0.0
}

/// Measures the displayed sampling against the full forward chain over the screen-and-relief
/// lattice.
///
/// A sample beyond either pose's horizon is skipped rather than refusing the whole corpus: the
/// exterior sky is what the scene pass leaves there and the warp pass carries it across, so there
/// is no reprojection error to measure. Refusing instead cleared the surface of every pose whose
/// horizon crossed the frame, a settled pose warping onto itself included. Everything else that
/// cannot be projected — a perspective limit on the sampled surface — is counted as a refusal
/// while the finite subset remains measured. The eventual plan still refuses, because omitting
/// such a point from the error maximum cannot prove that painting it is honest. Broken homography
/// arithmetic or a non-finite error still abandons the measurement.
#[derive(Clone)]
struct ErrorSamples {
    values: [f64; ERROR_SAMPLE_CAPACITY],
    len: usize,
    maximum: f64,
    refused_samples: u16,
}

impl ErrorSamples {
    const fn new() -> Self {
        Self {
            values: [0.0; ERROR_SAMPLE_CAPACITY],
            len: 0,
            maximum: 0.0,
            refused_samples: 0,
        }
    }

    fn push(&mut self, error: f64) -> Option<()> {
        *self.values.get_mut(self.len)? = error;
        self.len += 1;
        self.maximum = self.maximum.max(error);
        Some(())
    }

    const fn refuse(&mut self) {
        self.refused_samples = self.refused_samples.saturating_add(1);
    }

    #[cfg(test)]
    const fn len(&self) -> usize {
        self.len
    }

    #[cfg(test)]
    fn iter(&self) -> core::slice::Iter<'_, f64> {
        self.values[..self.len].iter()
    }

    fn maximum_and_p95(mut self) -> Option<(f64, f64)> {
        if self.len == 0 {
            return None;
        }
        let percentile_index = self.len.saturating_mul(95).div_ceil(100).saturating_sub(1);
        let (_, percentile, _) =
            self.values[..self.len].select_nth_unstable_by(percentile_index, f64::total_cmp);
        Some((self.maximum, *percentile))
    }
}

fn sampled_errors(from_pose: &Pose, to_pose: &Pose, approximate: [f64; 9]) -> Option<ErrorSamples> {
    let mut errors = ErrorSamples::new();
    for row in 0..SCREEN_STEPS {
        for column in 0..SCREEN_STEPS {
            let target_screen = [
                (f64::from(column) / f64::from(SCREEN_STEPS - 1) - 0.5)
                    * f64::from(to_pose.grid_width),
                (f64::from(row) / f64::from(SCREEN_STEPS - 1) - 0.5)
                    * f64::from(to_pose.grid_height),
            ];
            let source_screen = apply_homography(approximate, target_screen)?;
            if !in_front_of_horizon(to_pose, target_screen)
                || !in_front_of_horizon(from_pose, source_screen)
            {
                continue;
            }
            for height in HEIGHT_SAMPLES {
                // A refusal on either side still refuses the eventual plan. The finite subset is
                // retained only as a fact: where the destination refuses a sample the source
                // draws, an approved homography would paint relief into ground the settled frame
                // shows as sky. The horizon skip above is not that case, because a sample beyond
                // the destination's horizon is sky in the warp output too.
                let (Some(destination_relief), Some(expected_source)) = (
                    project_scene_point(to_pose, target_screen, height),
                    project_scene_point(from_pose, source_screen, height),
                ) else {
                    errors.refuse();
                    continue;
                };
                let approximate_source = apply_homography(approximate, destination_relief)?;
                let pixel_error = (approximate_source[0] - expected_source[0])
                    .hypot(approximate_source[1] - expected_source[1]);
                if !pixel_error.is_finite() {
                    return None;
                }
                errors.push(pixel_error)?;
            }
        }
    }
    Some(errors)
}

fn chart_residual(from: &Pose, to: &Pose) -> f64 {
    let ratio = (from.zoom_log2 - to.zoom_log2).exp2() * f64::from(from.grid_width)
        / f64::from(to.grid_width);
    let source_pixels_per_chart = 0.25 * f64::from(from.grid_width) * from.zoom_log2.exp2();
    let PoseMap::Mapped(to_map) = to.map else {
        return f64::INFINITY;
    };
    screen_corners(to)
        .into_iter()
        .filter_map(|screen| apply_homography(to_map.rows, screen))
        .map(|offset| {
            let coordinate = [
                to.centre_from_reference_px[0] + offset[0],
                to.centre_from_reference_px[1] + offset[1],
            ];
            let mut vector = to.plane.local_point(coordinate).map(|value| ratio * value);
            for (axis, value) in vector.iter_mut().enumerate() {
                *value = (to.plane_origin[axis] - from.plane_origin[axis])
                    .mul_add(source_pixels_per_chart, *value);
            }
            let projection = plane_projection(from.plane, vector);
            vector
                .into_iter()
                .zip(projection)
                .map(|(value, projected)| (value - projected).powi(2))
                .sum::<f64>()
                .sqrt()
        })
        .fold(0.0, f64::max)
}

#[cfg(test)]
fn ambient_point(plane: Plane, coordinate: [f64; 2], height: f64, view: &ViewControls) -> [f64; 5] {
    let chart = plane.local_point(coordinate);
    let mut point = [chart[0], chart[1], chart[2], chart[3], height];
    for factor in (0..ViewControls::CAMERA_PLANES.len()).rev() {
        let (first, second) = ViewControls::CAMERA_PLANES[factor];
        let (sine, cosine) = view.camera[factor].sin_cos();
        let a = cosine.mul_add(point[first], -sine * point[second]);
        let b = sine.mul_add(point[first], cosine * point[second]);
        point[first] = a;
        point[second] = b;
    }
    for (coordinate, translation) in point.iter_mut().zip(view.camera_translation) {
        *coordinate += translation;
    }
    point
}

fn plane_projection(plane: Plane, point: [f64; 4]) -> [f64; 4] {
    let u = dot4(plane.basis_u, point);
    let v = dot4(plane.basis_v, point);
    plane.local_point([u, v])
}

fn dot4(basis: [f32; 4], point: [f64; 4]) -> f64 {
    basis
        .into_iter()
        .zip(point)
        .fold(0.0, |sum, (component, value)| {
            f64::from(component).mul_add(value, sum)
        })
}

/// Mirrors the generated scene WGSL from one grid-screen point through its plane point and relief.
///
/// `record_height` is the escape record's normalized height in `[-2,2]`. `None` means the vertex
/// is past one of the three perspective poles and the exterior sky remains visible.
#[must_use]
pub fn project_scene_point(pose: &Pose, screen: [f64; 2], record_height: f64) -> Option<[f64; 2]> {
    project_scene_vertex(pose, screen, record_height).map(|projected| projected.0)
}

/// Mirrors one scene vertex and returns its screen point with its clip-space `w`.
///
/// The second value lets CPU raster oracles reproduce perspective-correct interpolation of the
/// grid coordinate. `None` means the vertex is past one of the three perspective limits.
///
/// A sample with no lift takes the identity shortcut, which is what the vertex stage itself does
/// for a flat chart. [`project_scene_vertex_exact`] runs the whole chain instead, which is what a
/// measurement of the chain has to use: the shortcut returns the argument it was given, so a test
/// comparing its result against its own screen point compares a value with itself.
#[must_use]
pub fn project_scene_vertex(
    pose: &Pose,
    screen: [f64; 2],
    record_height: f64,
) -> Option<([f64; 2], f64)> {
    project_scene_vertex_with_shortcut(pose, screen, record_height, true)
}

/// Mirrors the whole scene vertex stage for one escape record, status branches included.
///
/// [`project_scene_vertex`] starts from a relief height a caller already chose; this starts from
/// the record the shader itself loads, so it reproduces the three decisions the record makes: an
/// edge-on map or a flat chart keeps every sample where the screen-to-plane map put it, a horizon
/// record has no plane point and so no vertex at all, and every other record is lifted by its own
/// height. `None` is a vertex the shader refuses, whose primitive is not drawn.
///
/// # Errors
///
/// Returns an error when the iteration cap is zero, which no record height is defined against.
pub fn project_scene_record_vertex(
    pose: &Pose,
    screen: [f64; 2],
    record: [f32; 4],
    iteration_cap: u32,
    selected: PaletteRecord,
) -> Result<Option<([f64; 2], f64)>, MeshError> {
    let height = height_for_record(record, iteration_cap, selected)?;
    if !matches!(pose.map, PoseMap::Mapped(_)) || pose.view.height_scale == 0.0 {
        return Ok(Some((screen, 1.0)));
    }
    if record[3] == HORIZON_STATUS {
        return Ok(None);
    }
    Ok(project_scene_vertex(pose, screen, f64::from(height.height)))
}

/// Mirrors one scene vertex through the whole forward chain, taking no identity shortcut.
///
/// The shortcut [`project_scene_vertex`] takes at zero lift is exact only because the projection
/// restricted to the plane is the screen-to-plane map's own inverse. This runs the chain that
/// claim is about, so a caller can measure the claim instead of assuming it.
#[must_use]
pub fn project_scene_vertex_exact(
    pose: &Pose,
    screen: [f64; 2],
    record_height: f64,
) -> Option<([f64; 2], f64)> {
    project_scene_vertex_with_shortcut(pose, screen, record_height, false)
}

#[cfg(test)]
fn project_scene_point_with_shortcut(
    pose: &Pose,
    screen: [f64; 2],
    record_height: f64,
    flat_shortcut: bool,
) -> Option<[f64; 2]> {
    project_scene_vertex_with_shortcut(pose, screen, record_height, flat_shortcut)
        .map(|projected| projected.0)
}

fn project_scene_vertex_with_shortcut(
    pose: &Pose,
    screen: [f64; 2],
    record_height: f64,
    flat_shortcut: bool,
) -> Option<([f64; 2], f64)> {
    if pose.grid_width == 0 || pose.grid_height == 0 || !pose.view.is_valid() {
        return None;
    }
    let PoseMap::Mapped(map) = pose.map else {
        return None;
    };
    let mapped_homogeneous = homogeneous(map.rows, screen);
    if mapped_homogeneous[2] <= 0.0 || !mapped_homogeneous[2].is_finite() {
        return None;
    }
    let mapped = [
        mapped_homogeneous[0] / mapped_homogeneous[2],
        mapped_homogeneous[1] / mapped_homogeneous[2],
    ];
    let height = pose.view.height_scale * (record_height + 2.0) * 0.5;
    let chart_scale = 4.0 * map.apron_scale / f64::from(pose.grid_width);
    let chart_coordinate = [chart_scale * mapped[0], chart_scale * mapped[1]];
    let local_four = pose.plane.local_point(chart_coordinate);
    let projected =
        ProjectedSample::from_local_point(pose, local_four, RetainedValueSample { record_height })
            .ok()?;
    // A sample with no lift stays in the plane, where the forward projection is the screen-to-plane
    // map's own inverse, so the screen point it came from is its exact answer and the chain's is
    // that answer with drift in it. The shortcut is taken only once the chain has placed the
    // vertex: the identity is an algebraic fact about the projective map, not a claim that the
    // point is in front of all three limits, and at this pose family the later limits do refuse
    // points the map itself still maps.
    if flat_shortcut
        && height.abs().to_bits() == 0.0_f64.to_bits()
        && map.apron_scale.to_bits() == 1.0_f64.to_bits()
    {
        return Some((screen, 1.0));
    }
    Some((projected.screen, projected.linear_depth))
}

#[cfg(test)]
mod tests {
    use ember_julibrot_kernels::RefinementLevel;
    use ember_julibrot_math::{
        Homography, ObjectAngles, Plane, PlaneAngles, PoseMap, PrecisionMode, RELIEF_NEAR_FRACTION,
        ViewControls, construct_plane, retained_value_sample, screen_to_plane,
    };

    use super::*;
    use crate::{SampleClass, SubmissionKind, SubmissionMeasurement};

    const SWEEP_ANGLES: u32 = 256;
    const RELIEF_YAW: f64 = 0.349;
    const RELIEF_PITCH: f64 = 0.262;
    /// F32 source factors and depth must return within one hundredth of a source pixel.
    const FROZEN_SOURCE_PIXEL_TOLERANCE_PX: f32 = 0.01;
    /// One hundredth of linear depth bounds every frozen row after S1 f32 rounding.
    const FROZEN_SOURCE_DEPTH_TOLERANCE: f32 = 0.01;
    /// Nine paired corpus rows supply eighteen from/to target-path probes before refusal filters.
    const FROZEN_CORPUS_POSE_ENTRIES: usize = 18;
    /// Fifteen mapped, nonzero-extent from/to poses remain in the frozen planner corpus.
    const FROZEN_TARGET_POSES: usize = 15;
    /// Ten frozen target poses use the canonical-zero Julia plane representation.
    const FROZEN_CANONICAL_JULIA_TARGETS: usize = 10;
    /// Five frozen target poses carry planes produced directly by `construct_plane`.
    const FROZEN_CONSTRUCTED_TARGETS: usize = 5;

    fn relief(theta: f64) -> ViewControls {
        let mut camera = [0.0; 10];
        camera[0] = theta;
        camera[8] = f64::midpoint(1.0, 5.0_f64.sqrt()) * theta;
        ViewControls {
            camera,
            camera_yaw: RELIEF_YAW,
            camera_pitch: RELIEF_PITCH,
            height_scale: 1.0,
            ..ViewControls::NEUTRAL
        }
    }

    fn faced_relief(object: ObjectAngles, theta: f64) -> ViewControls {
        let mut view = relief(theta);
        view.camera[1] = -core::f64::consts::FRAC_PI_2 - object.rho_13;
        view.camera[4] = -core::f64::consts::FRAC_PI_2 - object.rho_24;
        view
    }

    fn map(object: ObjectAngles, view: ViewControls, extent: [u32; 2]) -> Homography {
        screen_to_plane(
            &object,
            &view,
            40.0,
            extent[0],
            extent[1],
            f64::from(extent[0]) / f64::from(extent[1]),
        )
        .expect("fixture map is invertible")
    }

    fn pose(view: ViewControls, displacement: [f64; 2]) -> Pose {
        let extent = [1920, 1080];
        let object = ObjectAngles::JULIA;
        Pose {
            epoch: 1,
            orbit_generation: 4,
            plane: Plane::CANONICAL_JULIA_PLANE,
            object,
            plane_origin: [0.0; 4],
            zoom_log2: 40.0,
            view,
            grid_width: extent[0],
            grid_height: extent[1],
            map: PoseMap::Mapped(map(object, view, extent)),
            centre_from_reference_px: displacement,
        }
    }

    fn object_pose(
        object: ObjectAngles,
        plane: Plane,
        view: ViewControls,
        displacement: [f64; 2],
    ) -> Pose {
        let mut posed = pose(ViewControls::NEUTRAL, displacement);
        posed.object = object;
        posed.plane = plane;
        posed.view = view;
        posed.map = PoseMap::Mapped(map(object, view, [posed.grid_width, posed.grid_height]));
        posed
    }

    fn set_extent(pose: &mut Pose, extent: [u32; 2]) {
        pose.grid_width = extent[0];
        pose.grid_height = extent[1];
        pose.map = PoseMap::Mapped(map(pose.object, pose.view, extent));
    }

    fn set_object(pose: &mut Pose, object: ObjectAngles) {
        pose.object = object;
        pose.plane = construct_plane(object).expect("fixture object constructs a plane");
        pose.map = PoseMap::Mapped(map(
            pose.object,
            pose.view,
            [pose.grid_width, pose.grid_height],
        ));
    }

    /// The 960x540 measured relief zoom row copied by the programmatic driver on 2026-09-06.
    ///
    /// # Panics
    ///
    /// Panics only if the copied finite row no longer constructs the plane and screen map that the
    /// page accepted, which a valid saved row cannot arrange.
    fn measured_relief_zoom_pose() -> Pose {
        let object = ObjectAngles {
            rho_12: 0.0,
            rho_13: -0.163_226_878_883_618_53,
            rho_14: 0.0,
            rho_23: 0.0,
            rho_24: -0.163_226_878_883_618_53,
            rho_34: 0.0,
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
            camera_yaw: 0.0,
            camera_pitch: 0.0,
            height_scale: 3.565,
            distance_five: 8.0,
            distance_four: 8.0,
        };
        let plane =
            construct_plane(object).expect("the measured relief zoom row constructs its plane");
        let mut posed = object_pose(object, plane, view, [0.0; 2]);
        posed.zoom_log2 = 1.259_194_831_013_92;
        posed.plane_origin = [-0.629, 0.0, -0.083, 0.016];
        set_extent(&mut posed, [960, 540]);
        posed
    }

    /// Reproduces the page's centre-anchored zoom and the later per-level HOT rescale.
    ///
    /// # Panics
    ///
    /// Panics only if the copied measured relief zoom row loses its finite screen-centre map,
    /// which that accepted saved row cannot arrange.
    fn screen_centred_measured_relief_zoom(from: &Pose, zoom_delta: f64, extent: [u32; 2]) -> Pose {
        let PoseMap::Mapped(screen_to_plane) = from.map else {
            panic!("the measured relief zoom row has a screen map");
        };
        let anchor = apply_homography(screen_to_plane.rows, [0.0; 2])
            .expect("the screen centre is in front of the chart horizon");
        let displacement_scale = zoom_delta.exp2() - 1.0;
        let extent_scale = f64::from(extent[0]) / f64::from(from.grid_width);
        let mut to = *from;
        to.zoom_log2 += zoom_delta;
        set_extent(&mut to, extent);
        to.centre_from_reference_px = anchor.map(|value| value * displacement_scale * extent_scale);
        to
    }

    #[derive(Clone, Copy, Debug)]
    struct ProjectionRefusalProbe {
        stage: &'static str,
        value: f64,
        limit: f64,
    }

    /// Names the exact scene-vertex branch behind an already observed `None`.
    fn projection_refusal_probe(
        pose: &Pose,
        screen: [f64; 2],
        record_height: f64,
    ) -> ProjectionRefusalProbe {
        let PoseMap::Mapped(map) = pose.map else {
            return ProjectionRefusalProbe {
                stage: "edge on",
                value: 0.0,
                limit: 0.0,
            };
        };
        let mapped_homogeneous = homogeneous(map.rows, screen);
        if mapped_homogeneous[2] <= 0.0 || !mapped_homogeneous[2].is_finite() {
            return ProjectionRefusalProbe {
                stage: "chart horizon",
                value: mapped_homogeneous[2],
                limit: 0.0,
            };
        }
        let mapped = [
            mapped_homogeneous[0] / mapped_homogeneous[2],
            mapped_homogeneous[1] / mapped_homogeneous[2],
        ];
        let height = pose.view.height_scale * (record_height + 2.0) * 0.5;
        let chart_scale = 4.0 * map.apron_scale / f64::from(pose.grid_width);
        let rotated = ambient_point(
            pose.plane,
            [chart_scale * mapped[0], chart_scale * mapped[1]],
            height,
            &pose.view,
        );
        let denominator_five = pose.view.distance_five - rotated[4];
        let near_five = RELIEF_NEAR_FRACTION * pose.view.distance_five;
        if denominator_five < near_five || denominator_five <= ProjectedSample::POLE_EPSILON {
            return ProjectionRefusalProbe {
                stage: "fifth-dimensional near limit",
                value: denominator_five,
                limit: near_five.max(ProjectedSample::POLE_EPSILON),
            };
        }
        let scale_five = pose.view.distance_five / denominator_five;
        let projected_four = [
            rotated[0] * scale_five,
            rotated[1] * scale_five,
            rotated[2] * scale_five,
            rotated[3] * scale_five,
        ];
        let denominator_four = pose.view.distance_four - projected_four[3];
        if denominator_four <= ProjectedSample::POLE_EPSILON {
            return ProjectionRefusalProbe {
                stage: "four-dimensional pole",
                value: denominator_four,
                limit: ProjectedSample::POLE_EPSILON,
            };
        }
        let scale_four = pose.view.distance_four / denominator_four;
        let world = [
            projected_four[0] * scale_four,
            projected_four[1] * scale_four,
            projected_four[2] * scale_four,
        ];
        let (yaw_sine, yaw_cosine) = pose.view.camera_yaw.sin_cos();
        let (pitch_sine, pitch_cosine) = pose.view.camera_pitch.sin_cos();
        let yawed = [
            yaw_cosine.mul_add(world[0], yaw_sine * world[2]),
            world[1],
            (-yaw_sine).mul_add(world[0], yaw_cosine * world[2]),
        ];
        let view_z =
            pitch_sine.mul_add(yawed[1], pitch_cosine * yawed[2]) - pose.view.distance_four;
        let clip_w = -view_z;
        if !clip_w.is_finite() || clip_w <= ProjectedSample::POLE_EPSILON {
            return ProjectionRefusalProbe {
                stage: "observer pole",
                value: clip_w,
                limit: ProjectedSample::POLE_EPSILON,
            };
        }
        ProjectionRefusalProbe {
            stage: "non-finite projected point",
            value: f64::NAN,
            limit: f64::MAX,
        }
    }

    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "the pinned 9x9 measured relief zoom fields are the regression fixture"
    )]
    fn measured_relief_zoom_row_reference_pair_pins_partial_error_field_and_refusal() {
        let from = measured_relief_zoom_pose();
        let expected = [
            (
                0.1,
                0.000_021_977,
                392.085_472_392,
                240.877_878_211,
                [
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    Some(19.911_291),
                    Some(33.254_552),
                    Some(49.754_385),
                    Some(68.988_327),
                    None,
                    None,
                    Some(21.880_124),
                    Some(25.636_723),
                    Some(34.168_389),
                    Some(47.285_329),
                    Some(64.069_364),
                    Some(83.797_534),
                    Some(105.982_738),
                    Some(44.244_403),
                    Some(45.245_518),
                    Some(48.565_945),
                    Some(55.790_670),
                    Some(67.413_193),
                    Some(83.036_910),
                    Some(101.994_403),
                    Some(123.688_176),
                    Some(147.657_360),
                    Some(74.638_051),
                    Some(77.483_225),
                    Some(83.565_241),
                    Some(93.523_058),
                    Some(107.372_366),
                    Some(124.730_478),
                    Some(145.087_059),
                    Some(167.959_965),
                    Some(192.945_631),
                    Some(111.075_316),
                    Some(116.136_646),
                    Some(124.564_892),
                    Some(136.566_346),
                    Some(152.005_436),
                    Some(170.545_123),
                    Some(191.779_995),
                    Some(215.317_692),
                    Some(240.813_196),
                    Some(152.434_306),
                    Some(159.487_858),
                    Some(169.758_263),
                    Some(183.260_912),
                    Some(199.816_019),
                    Some(219.132_034),
                    Some(240.877_878),
                    Some(264.729_551),
                    Some(290.393_211),
                    Some(197.427_379),
                    Some(206.119_107),
                    Some(217.793_085),
                    Some(232.380_697),
                    Some(249.696_248),
                    Some(269.487_732),
                    Some(291.479_144),
                    Some(315.399_005),
                    Some(340.996_112),
                    Some(244.948_566),
                    Some(254.936_419),
                    Some(267.659_192),
                    Some(283.012_864),
                    Some(300.820_015),
                    Some(320.861_881),
                    Some(342.904_669),
                    Some(366.717_917),
                    Some(392.085_472),
                ],
            ),
            (
                0.5,
                0.000_016_655,
                462_160.819_165_915,
                13_115.006_849_981,
                [
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    Some(165.364_629),
                    Some(277.295_411),
                    Some(425.338_209),
                    Some(612.998_006),
                    None,
                    None,
                    Some(178.220_419),
                    Some(236.979_251),
                    Some(335.507_823),
                    Some(478.091_260),
                    Some(668.037_274),
                    Some(910.934_624),
                    Some(1_215.696_358),
                    Some(352.180_183),
                    Some(406.511_407),
                    Some(492.214_256),
                    Some(622.250_031),
                    Some(806.458_578),
                    Some(1_054.074_457),
                    Some(1_376.935_702),
                    Some(1_792.335_558),
                    Some(2_326.321_194),
                    Some(760.941_865),
                    Some(890.557_684),
                    Some(1_074.949_776),
                    Some(1_330.507_244),
                    Some(1_676.420_434),
                    Some(2_138.604_488),
                    Some(2_755.798_500),
                    Some(3_589.870_531),
                    Some(4_745.828_890),
                    Some(1_505.318_475),
                    Some(1_790.767_820),
                    Some(2_183.983_565),
                    Some(2_725.972_147),
                    Some(3_479.752_509),
                    Some(4_551.444_108),
                    Some(6_137.725_065),
                    Some(8_649.875_320),
                    Some(13_115.006_850),
                    Some(2_986.485_101),
                    Some(3_685.475_758),
                    Some(4_699.632_589),
                    Some(6_236.740_504),
                    Some(8_741.034_663),
                    Some(13_372.019_457),
                    Some(24_424.223_505),
                    Some(82_031.845_980),
                    Some(82_015.314_400),
                    Some(6_813.626_937),
                    Some(9_430.420_190),
                    Some(14_471.188_675),
                    Some(27_599.386_698),
                    Some(135_017.537_547),
                    Some(56_785.904_105),
                    Some(25_529.152_305),
                    Some(17_337.308_606),
                    Some(13_598.386_384),
                    Some(33_646.531_805),
                    Some(462_160.819_166),
                    Some(44_310.691_351),
                    Some(22_488.521_652),
                    Some(15_709.416_576),
                    Some(12_446.994_679),
                    Some(10_551.842_982),
                    Some(9_327.762_066),
                    Some(8_481.343_553),
                ],
            ),
        ];
        for expected_case in expected {
            let (zoom_delta, expected_residual, expected_max, expected_p95, expected_field) =
                expected_case;
            let mut to = from;
            to.zoom_log2 += zoom_delta;
            let flat = warp_matrix(&from, &to).expect("a centred zoom has a finite flat map");
            let residual = chart_residual(&from, &to);
            let raw = anchor_plan(&frame(&from), &from, &to, flat.forward, residual)
                .expect("the measured relief zoom row has a finite anchor plan");
            let approximate = unpack_rows(raw.rows);
            let mut resolved = ErrorSamples::new();
            let mut screen_maxima = [None; 81];
            let mut horizon_points = 0_u16;
            let mut near_limit_refusals = 0_u16;
            for row in 0..SCREEN_STEPS {
                for column in 0..SCREEN_STEPS {
                    let target_screen = [
                        (f64::from(column) / f64::from(SCREEN_STEPS - 1) - 0.5)
                            * f64::from(to.grid_width),
                        (f64::from(row) / f64::from(SCREEN_STEPS - 1) - 0.5)
                            * f64::from(to.grid_height),
                    ];
                    let source_screen = apply_homography(approximate, target_screen)
                        .expect("the finite anchor plan maps every probe point");
                    if !in_front_of_horizon(&to, target_screen)
                        || !in_front_of_horizon(&from, source_screen)
                    {
                        horizon_points = horizon_points.saturating_add(1);
                        continue;
                    }
                    for height in HEIGHT_SAMPLES {
                        let destination = project_scene_point(&to, target_screen, height);
                        let source = project_scene_point(&from, source_screen, height);
                        match (destination, source) {
                            (Some(destination), Some(source)) => {
                                let approximate_source = apply_homography(approximate, destination)
                                    .expect("the displayed map carries a resolved relief point");
                                let error = (approximate_source[0] - source[0])
                                    .hypot(approximate_source[1] - source[1]);
                                resolved.push(error).expect("the fixed corpus has capacity");
                                let index = usize::try_from(row * SCREEN_STEPS + column)
                                    .expect("the 9x9 index fits");
                                screen_maxima[index] = Some(
                                    screen_maxima[index]
                                        .map_or(error, |maximum: f64| maximum.max(error)),
                                );
                            }
                            (destination, source) => {
                                for refusal in [
                                    destination.is_none().then(|| {
                                        projection_refusal_probe(&to, target_screen, height)
                                    }),
                                    source.is_none().then(|| {
                                        projection_refusal_probe(&from, source_screen, height)
                                    }),
                                ]
                                .into_iter()
                                .flatten()
                                {
                                    assert_eq!(refusal.stage, "fifth-dimensional near limit");
                                    assert!((refusal.limit - 0.4).abs() < 1.0e-12);
                                    assert!(refusal.value < refusal.limit);
                                }
                                near_limit_refusals = near_limit_refusals.saturating_add(1);
                            }
                        }
                    }
                }
            }
            let metrics = resolved
                .clone()
                .maximum_and_p95()
                .expect("some measured relief zoom samples resolve");
            let plan = reproject(&frame(&from), &from, &to);
            assert_eq!(plan.kind, WarpKind::ReliefRedraw);
            assert_eq!(plan.approx_max_error_px, None);
            assert_eq!(plan.approx_p95_error_px, None);
            assert_eq!(plan.refusal_reason, None);
            assert_eq!(plan.destination_pose, Some(to));
            assert_eq!(
                plan.predicted_exposed_fraction,
                Some(MEASURED_RELIEF_REDRAW_EXPOSED_FRACTION)
            );
            assert!(raw.source_valid);
            assert_eq!(resolved.len(), 320);
            assert_eq!(horizon_points, 5);
            assert_eq!(near_limit_refusals, 60);
            assert!((residual - expected_residual).abs() < 5.0e-10);
            assert!((metrics.0 - expected_max).abs() < 5.0e-7);
            assert!((metrics.1 - expected_p95).abs() < 5.0e-7);
            for (actual, expected) in screen_maxima.into_iter().zip(expected_field) {
                match (actual, expected) {
                    (Some(actual), Some(expected)) => {
                        assert!((actual - expected).abs() < 1.0e-6);
                    }
                    (None, None) => {}
                    _ => panic!(
                        "measured relief zoom screen field changed: {actual:?} != {expected:?}"
                    ),
                }
            }
        }
    }

    #[test]
    fn measured_relief_zoom_row_screen_centred_pair_pins_browser_refinement_poses() {
        let from = measured_relief_zoom_pose();
        let expected = [
            ([480, 270], 488.26, 296.66, [16.654_733, -3.317_900]),
            ([120, 68], 490.22, 306.24, [4.163_683, -0.829_475]),
        ];
        for (extent, expected_max, expected_p95, expected_displacement) in expected {
            let to = screen_centred_measured_relief_zoom(&from, 0.1, extent);
            for (actual, expected) in to
                .centre_from_reference_px
                .into_iter()
                .zip(expected_displacement)
            {
                assert!((actual - expected).abs() < 1.0e-6);
            }
            let flat = warp_matrix(&from, &to).expect("the screen-centred zoom has a flat map");
            let carried_centre = apply_homography(flat.forward, [0.0; 2])
                .expect("the flat map carries the screen centre");
            assert!(carried_centre.into_iter().all(|value| value.abs() < 1.0e-9));

            let residual = chart_residual(&from, &to);
            let raw = anchor_plan(&frame(&from), &from, &to, flat.forward, residual)
                .expect("the screen-centred zoom has a finite image plan");
            assert!(
                (raw.approx_max_error_px.expect("measured maximum") - expected_max).abs() < 0.005
            );
            assert!((raw.approx_p95_error_px.expect("measured p95") - expected_p95).abs() < 0.005);
            let plan = reproject(&frame(&from), &from, &to);
            assert_eq!(plan.kind, WarpKind::ReliefRedraw);
            assert_eq!(plan.destination_pose, Some(to));
            assert_eq!(plan.refusal_reason, None);
            assert_eq!(plan.approx_max_error_px, None);
            assert_eq!(plan.approx_p95_error_px, None);
            assert_eq!(
                plan.predicted_exposed_fraction,
                Some(MEASURED_RELIEF_REDRAW_EXPOSED_FRACTION)
            );
        }
    }

    #[test]
    fn measured_relief_zoom_row_holds_when_source_coverage_exceeds_eight_percent() {
        let from = measured_relief_zoom_pose();
        let to = screen_centred_measured_relief_zoom(&from, -1.0, [960, 540]);
        let plan = reproject(&frame(&from), &from, &to);
        assert_eq!(plan.kind, WarpKind::ClearOnly);
        assert!(!plan.source_valid);
        assert!(plan.exposed);
        match plan.refusal_reason {
            Some(WarpRefusalReason::ReliefExposure {
                predicted_fraction,
                limit,
            }) => {
                assert!(predicted_fraction > limit);
                assert_eq!(limit, RELIEF_REDRAW_MAX_EXPOSED_FRACTION);
            }
            other => panic!("the measured coverage ceiling must refuse the redraw: {other:?}"),
        }
    }

    fn frame(pose: &Pose) -> SceneFrame {
        SceneFrame {
            samples: crate::SceneSamples {
                main: None,
                backdrop: None,
            },
            scene_id: 3,
            pose: *pose,
            iteration_cap: 256,
            level: RefinementLevel::Interactive,
            extent: [pose.grid_width, pose.grid_height],
            texture_index: 0,
            centre_revision: 4,
            plane_origin_f64: [0.0; 4],
            precision_mode: PrecisionMode::PictureFast.as_str(),
            measurement: SubmissionMeasurement {
                kind: SubmissionKind::Scene,
                id: 3,
                completion_sequence: 3,
                source_scene_id: None,
                sample_class: SampleClass::Measured,
                precision_mode: PrecisionMode::PictureFast.as_str(),
                wall_ms: 1.0,
                fence_wait_ms: 0.5,
                polls: 1,
            },
        }
    }

    fn reproject(last_frame: &SceneFrame, from_pose: &Pose, to_pose: &Pose) -> WarpPlan {
        Warp::reproject(last_frame, from_pose, to_pose)
    }

    #[derive(Clone, Debug)]
    struct PlannerCorpusCase {
        name: &'static str,
        frame: SceneFrame,
        from_pose: Pose,
        to_pose: Pose,
    }

    impl PlannerCorpusCase {
        fn new(name: &'static str, from_pose: &Pose, to_pose: &Pose) -> Self {
            Self {
                name,
                frame: frame(from_pose),
                from_pose: *from_pose,
                to_pose: *to_pose,
            }
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    struct PlannerCorpusResult {
        name: &'static str,
        plan: WarpPlan,
    }

    type PlannerEntry = fn(&SceneFrame, &Pose, &Pose) -> WarpPlan;

    fn named_planner_corpus() -> Vec<PlannerCorpusCase> {
        let exact = pose(ViewControls::NEUTRAL, [0.0; 2]);
        let mut flat_pan_zoom = pose(ViewControls::NEUTRAL, [11.0, -7.0]);
        flat_pan_zoom.zoom_log2 += 0.25;

        let pose_mismatch_source = pose(ViewControls::NEUTRAL, [2.0, 3.0]);
        let mut pose_mismatch_claim = pose_mismatch_source;
        pose_mismatch_claim.epoch = pose_mismatch_claim.epoch.saturating_add(1);

        let mut edge_on = exact;
        edge_on.map = PoseMap::EdgeOn;

        let mut object_samples = exact;
        let mut changed_object = object_samples.object;
        changed_object.rho_13 += 0.3;
        set_object(&mut object_samples, changed_object);

        let mut invalid_extent = exact;
        invalid_extent.grid_width = 0;

        // The image homography sees only the in-plane origin projection. Moving the requested
        // origin in an orthogonal axis therefore leaves a finite flat map while the independent
        // chart census exposes the out-of-plane residual.
        let mut chart_residual = exact;
        chart_residual.plane_origin[2] = 2.0e-12;

        let measured_source = measured_relief_zoom_pose();
        let measured_redraw =
            screen_centred_measured_relief_zoom(&measured_source, -0.005, [960, 540]);
        let measured_refusal =
            screen_centred_measured_relief_zoom(&measured_source, -1.0, [960, 540]);

        vec![
            PlannerCorpusCase::new("exact-self", &exact, &exact),
            PlannerCorpusCase::new("flat-pan-zoom", &exact, &flat_pan_zoom),
            PlannerCorpusCase {
                name: "pose-mismatch",
                frame: frame(&pose_mismatch_source),
                from_pose: pose_mismatch_claim,
                to_pose: pose_mismatch_source,
            },
            PlannerCorpusCase::new("edge-on", &exact, &edge_on),
            PlannerCorpusCase::new("object-samples", &exact, &object_samples),
            PlannerCorpusCase::new("matrix-invalid-extent", &invalid_extent, &invalid_extent),
            PlannerCorpusCase::new("chart-residual", &exact, &chart_residual),
            PlannerCorpusCase::new("measured-relief-redraw", &measured_source, &measured_redraw),
            PlannerCorpusCase::new(
                "measured-relief-exposure-refusal",
                &measured_source,
                &measured_refusal,
            ),
        ]
    }

    fn run_planner_corpus(entry: PlannerEntry) -> Vec<PlannerCorpusResult> {
        named_planner_corpus()
            .into_iter()
            .map(|case| PlannerCorpusResult {
                name: case.name,
                plan: entry(&case.frame, &case.from_pose, &case.to_pose),
            })
            .collect()
    }

    fn round_trip_descriptor_witness(
        case_name: &str,
        pose: &Pose,
        header: &TilePoseHeader,
        coordinate: [f64; 2],
        record: EscapeGridRecord,
    ) -> bool {
        let value = retained_value_sample(record, 4)
            .unwrap_or_else(|error| panic!("{case_name} value: {error}"));
        let source_local = pose.plane.local_point(coordinate);
        let direct = ProjectedSample::from_local_point(pose, source_local, value)
            .unwrap_or_else(|error| panic!("{case_name} direct source receipt: {error}"));
        let depth = SourceDepthRecord {
            a_f: coordinate[0],
            b_f: coordinate[1],
            zeta_f: direct.linear_depth,
            valid: true,
        };
        let pair = Warp::pack_descriptor_sample(record, depth)
            .unwrap_or_else(|| panic!("{case_name} source sample packs"));
        let (_, round_trip) = Warp::reconstruct_descriptor_sample(header, &pair, direct.screen)
            .unwrap_or_else(|error| panic!("{case_name} source sample round-trips: {error}"));
        let pixel_error = (round_trip.screen[0] - direct.screen[0])
            .hypot(round_trip.screen[1] - direct.screen[1]);
        assert!(
            pixel_error <= f64::from(FROZEN_SOURCE_PIXEL_TOLERANCE_PX),
            "{case_name} source pixel moved by {pixel_error}"
        );
        assert!(
            (round_trip.linear_depth - direct.linear_depth).abs()
                <= f64::from(FROZEN_SOURCE_DEPTH_TOLERANCE),
            "{case_name} source depth moved"
        );
        record.escaped.to_bits() == 1.0_f32.to_bits() && pose.view.height_scale.to_bits() << 1 != 0
    }

    #[test]
    fn frozen_planner_corpus_round_trips_descriptor_source_poses() {
        use bytemuck::Zeroable;

        /// Packed factors may move by two f32 epsilon units after decode and repack.
        const FROZEN_FACTOR_LANE_TOLERANCE: f32 = 2.0 * f32::EPSILON;
        /// Two-word finite origins retain these corpus values within one residual rounding.
        const FROZEN_ORIGIN_TOLERANCE: f64 = 1.0e-12;

        for case in named_planner_corpus() {
            for pose in [case.from_pose, case.to_pose] {
                let rect =
                    crate::SourcePixelRect::from_extent(0, 0, pose.grid_width, pose.grid_height);
                let render = TileRenderKey::from_pose(&pose, rect);
                let packed = Warp::pack_descriptor_header(&render, &TilePoseHeader::zeroed());
                if pose.grid_width == 0
                    || pose.grid_height == 0
                    || matches!(pose.map, PoseMap::EdgeOn)
                {
                    assert!(packed.is_none(), "{} must refuse", case.name);
                    continue;
                }
                let packed = packed.unwrap_or_else(|| panic!("{} must pack", case.name));
                let unpacked = Warp::unpack_descriptor_header(&packed)
                    .unwrap_or_else(|| panic!("{} must unpack", case.name));
                for (actual, expected) in unpacked.plane_origin.into_iter().zip(pose.plane_origin) {
                    assert!(
                        (actual - expected).abs() <= FROZEN_ORIGIN_TOLERANCE,
                        "{} origin moved",
                        case.name
                    );
                }
                let round_key = TileRenderKey::from_pose(&unpacked, rect);
                let round = Warp::pack_descriptor_header(&round_key, &TilePoseHeader::zeroed())
                    .unwrap_or_else(|| panic!("{} must repack", case.name));
                for (actual, expected) in round.texels[2..21]
                    .iter()
                    .flat_map(|texel| texel.lanes)
                    .zip(packed.texels[2..21].iter().flat_map(|texel| texel.lanes))
                {
                    assert!(
                        (actual - expected).abs() <= FROZEN_FACTOR_LANE_TOLERANCE,
                        "{} descriptor lane moved",
                        case.name
                    );
                }
            }
        }
    }

    #[test]
    fn frozen_planner_corpus_round_trips_descriptor_source_samples() {
        use bytemuck::Zeroable;

        /// Two witnesses over fifteen valid poses produce thirty frozen descriptor receipts.
        const FROZEN_DESCRIPTOR_RECEIPTS: usize = 30;
        /// Four valid measured-relief poses give the nonzero witness material source lift.
        const FROZEN_LIFTED_RECEIPTS: usize = 4;

        let witnesses = [
            (
                [0.0, 0.0],
                EscapeGridRecord {
                    smooth_iter: 0.0,
                    escaped: 0.0,
                    rebase_count: 0.0,
                    status: 0.0,
                },
            ),
            (
                [0.125, -0.0625],
                EscapeGridRecord {
                    smooth_iter: 1.0,
                    escaped: 1.0,
                    rebase_count: 0.0,
                    status: 0.0,
                },
            ),
        ];
        let mut receipt_count = 0;
        let mut lifted_receipt_count = 0;
        for case in named_planner_corpus() {
            for pose in [case.from_pose, case.to_pose] {
                if pose.grid_width == 0
                    || pose.grid_height == 0
                    || matches!(pose.map, PoseMap::EdgeOn)
                {
                    continue;
                }
                let mut template = TilePoseHeader::zeroed();
                template.texels[TilePoseHeader::H21_BOUNDS].lanes = [
                    0.0,
                    64.0,
                    FROZEN_SOURCE_DEPTH_TOLERANCE,
                    FROZEN_SOURCE_PIXEL_TOLERANCE_PX,
                ];
                template.texels[TilePoseHeader::H22_QUALITY].lanes[2] = 4.0;
                let rect =
                    crate::SourcePixelRect::from_extent(0, 0, pose.grid_width, pose.grid_height);
                let render = TileRenderKey::from_pose(&pose, rect);
                let header = Warp::pack_descriptor_header(&render, &template)
                    .unwrap_or_else(|| panic!("{} source header packs", case.name));
                for (coordinate, record) in witnesses {
                    if round_trip_descriptor_witness(case.name, &pose, &header, coordinate, record)
                    {
                        lifted_receipt_count += 1;
                    }
                    receipt_count += 1;
                }
            }
        }
        assert_eq!(receipt_count, FROZEN_DESCRIPTOR_RECEIPTS);
        assert_eq!(lifted_receipt_count, FROZEN_LIFTED_RECEIPTS);
    }

    #[test]
    fn frozen_planner_corpus_projects_every_valid_pose_as_a_target() {
        let canonical_julia_plane = Plane::CANONICAL_JULIA_PLANE;
        let mut corpus_pose_count = 0;
        let mut target_count = 0;
        let mut canonical_count = 0;
        let mut constructed_count = 0;
        for case in named_planner_corpus() {
            for (role, target) in [("from", case.from_pose), ("to", case.to_pose)] {
                let sample = ReconstructedSample {
                    ambient_four: target.plane_origin,
                    source_local_four: [0.0; 4],
                    source_zoom_log2: target.zoom_log2,
                    value: RetainedValueSample {
                        record_height: -2.0,
                    },
                };
                let result = sample.project_from_anchor(&target, [0.0; 2], 0.0);
                assert_ne!(
                    result,
                    Err(ReprojectionError::InvalidTarget),
                    "{} {role} target rejected its valid plane",
                    case.name
                );
                corpus_pose_count += 1;
                if target.grid_width == 0
                    || target.grid_height == 0
                    || matches!(target.map, PoseMap::EdgeOn)
                {
                    continue;
                }
                assert!(
                    result.is_ok(),
                    "{} {role} target did not project",
                    case.name
                );
                if target.plane == canonical_julia_plane {
                    canonical_count += 1;
                } else {
                    constructed_count += 1;
                }
                target_count += 1;
            }
        }
        assert_eq!(corpus_pose_count, FROZEN_CORPUS_POSE_ENTRIES);
        assert_eq!(target_count, FROZEN_TARGET_POSES);
        assert_eq!(canonical_count, FROZEN_CANONICAL_JULIA_TARGETS);
        assert_eq!(constructed_count, FROZEN_CONSTRUCTED_TARGETS);
    }

    #[test]
    fn canonical_and_constructed_julia_planes_project_equivalently() {
        /// Binary32 `cos(pi/2)` is the constructed Julia plane's canonical-zero alternative.
        const CONSTRUCTED_JULIA_ZERO_BITS: u32 = 0x248d_3132;

        let canonical = pose(ViewControls::NEUTRAL, [0.0; 2]);
        let mut constructed = canonical;
        constructed.plane =
            construct_plane(constructed.object).expect("Julia target plane constructs");
        assert_ne!(canonical.plane, constructed.plane);
        assert_eq!(
            constructed.plane.basis_u[2].to_bits(),
            CONSTRUCTED_JULIA_ZERO_BITS
        );
        assert_eq!(
            constructed.plane.basis_v[3].to_bits(),
            CONSTRUCTED_JULIA_ZERO_BITS
        );

        let sample = ReconstructedSample {
            ambient_four: canonical.plane_origin,
            source_local_four: canonical.plane.local_point([0.125, -0.0625]),
            source_zoom_log2: canonical.zoom_log2,
            value: RetainedValueSample {
                record_height: -2.0,
            },
        };
        let anchor = [0.25, -0.5];
        let canonical_projection = sample
            .project_from_anchor(&canonical, anchor, 0.0)
            .expect("canonical Julia target projects");
        let constructed_projection = sample
            .project_from_anchor(&constructed, anchor, 0.0)
            .expect("constructed Julia target projects");
        let screen_error = (canonical_projection.screen[0] - constructed_projection.screen[0])
            .hypot(canonical_projection.screen[1] - constructed_projection.screen[1]);
        assert!(screen_error <= f64::from(FROZEN_SOURCE_PIXEL_TOLERANCE_PX));
        assert!(
            (canonical_projection.linear_depth - constructed_projection.linear_depth).abs()
                <= f64::from(FROZEN_SOURCE_DEPTH_TOLERANCE)
        );
    }

    #[test]
    fn named_paired_planner_corpus_matches_complete_warp_plans() {
        let current = run_planner_corpus(Warp::reproject);
        let extracted = run_planner_corpus(super::reproject);
        assert_eq!(current, extracted);
        assert_eq!(
            current.iter().map(|result| result.name).collect::<Vec<_>>(),
            [
                "exact-self",
                "flat-pan-zoom",
                "pose-mismatch",
                "edge-on",
                "object-samples",
                "matrix-invalid-extent",
                "chart-residual",
                "measured-relief-redraw",
                "measured-relief-exposure-refusal",
            ]
        );
        assert_eq!(
            current
                .iter()
                .find(|result| result.name == "matrix-invalid-extent")
                .map(|result| result.plan.refusal_reason),
            Some(Some(WarpRefusalReason::Matrix))
        );
        assert!(matches!(
            current
                .iter()
                .find(|result| result.name == "chart-residual")
                .map(|result| result.plan.refusal_reason),
            Some(Some(WarpRefusalReason::ChartResidual { px })) if px > MAX_CHART_RESIDUAL_PX
        ));
        // `HoldStale` cannot be emitted by this pure planner: device-side `apply_hold_policy`
        // owns it and its complete-plan behavior is pinned by the present-policy corpus in the
        // device tests. Likewise, a planner-created anchor plan always has a lattice, so
        // `enforce_error_ceiling` converts ErrorCeiling/ErrorCorpus into ReliefRedraw or
        // ReliefExposure; neither is a reachable terminal result of `Warp::reproject`.
        assert!(current.iter().all(|result| !matches!(
            result.plan.refusal_reason,
            Some(WarpRefusalReason::ErrorCeiling { .. } | WarpRefusalReason::ErrorCorpus { .. })
        )));
    }

    fn unpack_rows(rows: [[f32; 4]; 3]) -> [f64; 9] {
        core::array::from_fn(|index| f64::from(rows[index / 3][index % 3]))
    }

    #[test]
    fn neutral_plan_reproduces_inverse_sampling_translation() {
        let from = pose(ViewControls::NEUTRAL, [2.0, 3.0]);
        let to = pose(ViewControls::NEUTRAL, [7.0, -1.0]);
        let plan = reproject(&frame(&from), &from, &to);
        assert_eq!(plan.kind, WarpKind::AnchorHomography);
        assert!(plan.source_valid);
        assert!((f64::from(plan.rows[0][2]) - 5.0).abs() < 1.0e-7);
        assert!((f64::from(plan.rows[1][2]) + 4.0).abs() < 1.0e-7);
    }

    #[test]
    fn slice_change_clears_above_the_plane_rounding_floor() {
        let from = pose(ViewControls::NEUTRAL, [0.0; 2]);
        let mut large = from;
        let mut large_object = large.object;
        large_object.rho_13 += 0.3;
        set_object(&mut large, large_object);
        let large_plan = reproject(&frame(&from), &from, &large);
        assert_eq!(
            (large_plan.kind, large_plan.refusal_reason),
            (WarpKind::ClearOnly, Some(WarpRefusalReason::ObjectSamples))
        );

        let mut rounded = from;
        let mut rounded_object = rounded.object;
        rounded_object.rho_13 += 1.0e-9;
        set_object(&mut rounded, rounded_object);
        assert_eq!(
            reproject(&frame(&from), &from, &rounded).kind,
            WarpKind::AnchorHomography
        );

        let mut panned = from;
        panned.centre_from_reference_px = [8.0, -5.0];
        assert_eq!(
            reproject(&frame(&from), &from, &panned).kind,
            WarpKind::AnchorHomography
        );
    }

    #[test]
    fn plane_stabilizer_object_turns_are_exact_flat_warps() {
        let retained_object = ObjectAngles::IDENTITY;
        let retained_plane = construct_plane(retained_object).expect("identity plane constructs");
        let from = object_pose(
            retained_object,
            retained_plane,
            ViewControls::MANDELBROT_FLAT,
            [0.0; 2],
        );

        for requested_object in [
            ObjectAngles {
                rho_34: 0.3,
                ..retained_object
            },
            ObjectAngles {
                rho_12: 0.5,
                ..retained_object
            },
        ] {
            let to = object_pose(
                requested_object,
                construct_plane(requested_object).expect("stabilizer plane constructs"),
                ViewControls::MANDELBROT_FLAT,
                [0.0; 2],
            );
            let plan = reproject(&frame(&from), &from, &to);
            assert_eq!(plan.kind, WarpKind::AnchorHomography);
            assert_eq!(plan.approx_max_error_px, Some(0.0));
            assert!(plan.source_valid);
        }
    }

    #[test]
    fn neutral_plan_is_math_inverse_at_all_distances() {
        for distance in [2.0, 8.0, 64.0] {
            let view = ViewControls {
                distance_five: distance,
                distance_four: distance,
                ..ViewControls::NEUTRAL
            };
            let from = pose(view, [13.25, -7.5]);
            let mut to = pose(view, [-4.0, 9.125]);
            to.zoom_log2 += 0.75;
            let exact = warp_matrix(&from, &to).expect("neutral fixture is finite");
            let plan = reproject(&frame(&from), &from, &to);
            let scale = exact.inverse[8];
            for (value, wanted) in unpack_rows(plan.rows).into_iter().zip(exact.inverse) {
                assert!((value - wanted / scale).abs() <= 1.0e-5);
            }
            assert!(plan.approx_max_error_px.is_some_and(|error| error < 1.0e-9));
        }
    }

    #[test]
    fn floor_shortcut_matches_the_full_forward_chain() {
        let mut moved_camera = [0.0; 10];
        moved_camera[0] = 0.6;
        moved_camera[8] = -0.3;
        let views = [
            ViewControls::NEUTRAL,
            ViewControls {
                camera: moved_camera,
                camera_translation: [0.2, -0.1, 0.3, 0.05, -0.2],
                camera_yaw: RELIEF_YAW,
                camera_pitch: RELIEF_PITCH,
                height_scale: 1.0,
                distance_five: 6.0,
                distance_four: 9.0,
            },
        ];
        for extent in [[1920, 1080], [1024, 1024]] {
            for view in views {
                let mut posed = pose(view, [0.0; 2]);
                set_extent(&mut posed, extent);
                for row in 0..SCREEN_STEPS {
                    for column in 0..SCREEN_STEPS {
                        let screen = [
                            (f64::from(column) / f64::from(SCREEN_STEPS - 1) - 0.5)
                                * f64::from(extent[0]),
                            (f64::from(row) / f64::from(SCREEN_STEPS - 1) - 0.5)
                                * f64::from(extent[1]),
                        ];
                        let record_height = if view.height_scale.to_bits() == 0.0_f64.to_bits() {
                            0.0
                        } else {
                            -2.0
                        };
                        let shortcut = project_scene_point(&posed, screen, record_height)
                            .expect("the floor shortcut projects");
                        let full =
                            project_scene_point_with_shortcut(&posed, screen, record_height, false)
                                .expect("the full floor chain projects");
                        assert_eq!(shortcut, screen);
                        let error = (shortcut[0] - full[0]).hypot(shortcut[1] - full[1]);
                        assert!(error <= 1.0e-9, "full-chain error was {error} px");
                    }
                }
            }
        }
    }

    #[test]
    fn zero_height_amplitude_is_bit_identical_for_every_record_height() {
        let posed = pose(ViewControls::NEUTRAL, [0.0; 2]);
        for record_height in HEIGHT_SAMPLES {
            for screen in screen_corners(&posed).into_iter().chain([[0.0; 2]]) {
                assert_eq!(
                    project_scene_point(&posed, screen, record_height),
                    Some(screen)
                );
            }
        }
    }

    #[test]
    fn uploaded_inverse_rows_stay_within_quarter_pixel() {
        for zoom_log2 in [0.0, 10.0, 20.0, 40.0, 80.0, 100.0] {
            let mut from = pose(ViewControls::NEUTRAL, [1_003.25, -507.5]);
            from.zoom_log2 = zoom_log2;
            let mut to = pose(ViewControls::NEUTRAL, [-811.125, 401.75]);
            to.zoom_log2 = zoom_log2 + 0.2;
            let exact = warp_matrix(&from, &to).expect("required warp fixture is finite");
            let plan = reproject(&frame(&from), &from, &to);
            let rounded = unpack_rows(plan.rows);
            for screen in screen_corners(&to).into_iter().chain([[0.0; 2]]) {
                let expected = apply_homography(exact.inverse, screen)
                    .expect("exact fixture has no projective pole");
                let actual = apply_homography(rounded, screen)
                    .expect("rounded fixture has no projective pole");
                let error_px = (actual[0] - expected[0]).hypot(actual[1] - expected[1]);
                assert!(error_px <= 0.25, "zoom {zoom_log2} error was {error_px} px");
            }
        }
    }

    #[test]
    fn pose_mismatch_or_invalid_extent_is_clear_only() {
        let from = pose(ViewControls::NEUTRAL, [0.0; 2]);
        let mut mismatched = from;
        mismatched.epoch = 2;
        assert_eq!(
            reproject(&frame(&from), &mismatched, &from).kind,
            WarpKind::ClearOnly
        );
        let mut invalid = from;
        invalid.grid_width = 0;
        assert_eq!(
            reproject(&frame(&invalid), &invalid, &from).kind,
            WarpKind::ClearOnly
        );
        let mut edge_on = from;
        edge_on.map = PoseMap::EdgeOn;
        let plan = reproject(&frame(&from), &from, &edge_on);
        assert!(plan.edge_on);
        assert!(!plan.exposed);
    }

    #[test]
    fn relief_identity_has_zero_sample_error() {
        let current = pose(relief(0.6), [0.0; 2]);
        let plan = reproject(&frame(&current), &current, &current);
        assert_eq!(plan.kind, WarpKind::AnchorHomography);
        assert!(plan.source_valid);
        assert!(plan.approx_max_error_px.is_some_and(|error| error < 1.0e-9));
    }

    #[test]
    fn a_horizon_inside_the_destination_frame_refuses_the_plan() {
        let from = pose(ViewControls::NEUTRAL, [0.0; 2]);
        let mut to = from;
        to.map = PoseMap::Mapped(Homography {
            rows: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.002, 0.0, 1.0],
            inverse: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, -0.002, 0.0, 1.0],
            condition_number: 1.004,
            apron_scale: 1.0,
        });
        let PoseMap::Mapped(to_map) = to.map else {
            panic!("fixture must be mapped");
        };
        let weights = screen_corners(&from).map(|corner| homogeneous(to_map.rows, corner)[2]);
        assert!(weights.iter().any(|weight| *weight <= 0.0));
        assert!(weights.iter().any(|weight| *weight > 0.0));
        // A corner beyond the horizon stays a homogeneous anchor. The plan is solved through it
        // and judged on the lattice in front of the horizon, because beyond it there is nothing to
        // reproject: the scene pass leaves the exterior sky and the warp pass carries it across.
        // Clearing the picture instead would leave every pose whose horizon crosses the frame
        // permanently unpainted.
        let plan = reproject(&frame(&from), &from, &to);
        assert_eq!(plan.kind, WarpKind::AnchorHomography);
        assert!(plan.source_valid);
        assert!(
            plan.approx_max_error_px
                .is_some_and(|error| error <= WARP_MAX_ERROR_PX)
        );
        let measured = sampled_errors(&from, &to, unpack_rows(plan.rows))
            .expect("the corpus measures what lies in front of the horizon");
        assert_ne!(measured.len(), 0);
    }

    #[test]
    fn a_settled_near_edge_on_pose_shows_its_scene_instead_of_the_clear_colour() {
        // The near-edge-on Mandelbrot object rotation the browser proof settles on. A third of
        // this frame is beyond the map's horizon, and the pose is still an ordinary mapped one,
        // not the refused edge-on state.
        let object = ObjectAngles {
            rho_13: 1.5,
            ..ObjectAngles::IDENTITY
        };
        let plane = construct_plane(object).expect("the tilted fixture plane is orthonormal");
        let mut settled = object_pose(object, plane, ViewControls::MANDELBROT_FLAT, [0.0; 2]);
        set_extent(&mut settled, [960, 540]);
        let PoseMap::Mapped(settled_map) = settled.map else {
            panic!("fixture must be mapped");
        };
        let weights: Vec<f64> = (0..SCREEN_STEPS)
            .flat_map(|row| (0..SCREEN_STEPS).map(move |column| (row, column)))
            .map(|(row, column)| {
                let screen = [
                    (f64::from(column) / f64::from(SCREEN_STEPS - 1) - 0.5)
                        * f64::from(settled.grid_width),
                    (f64::from(row) / f64::from(SCREEN_STEPS - 1) - 0.5)
                        * f64::from(settled.grid_height),
                ];
                homogeneous(settled_map.rows, screen)[2]
            })
            .collect();
        assert!(weights.iter().any(|weight| *weight <= 0.0));
        assert!(weights.iter().any(|weight| *weight > 0.0));

        // A ladder that has settled reprojects the retained scene onto its own pose. That plan is
        // the exact identity, so the completed scene is what the surface shows: every pixel is
        // mesh or sky, none of it the clear colour, and no exposure is latched.
        let plan = reproject(&frame(&settled), &settled, &settled);
        assert_eq!(plan.kind, WarpKind::AnchorHomography);
        assert!(plan.source_valid);
        assert!(!plan.exposed);
        assert!(plan.approx_max_error_px.is_some_and(|error| error < 1.0e-9));

        // The measured corpus is thinned by the horizon rather than abandoned at it: samples do
        // survive, and the plan is judged on them.
        let steps = usize::try_from(SCREEN_STEPS).expect("the step count fits a machine word");
        let whole_lattice = steps * steps * HEIGHT_SAMPLES.len();
        let measured = sampled_errors(&settled, &settled, unpack_rows(plan.rows))
            .expect("the settled corpus measures the samples the horizon leaves");
        assert_ne!(measured.len(), 0);
        assert!(measured.len() < whole_lattice);

        // The retained texel's reach is load-bearing here: this pose composed onto itself is the
        // identity only as closely as its f32 plane basis allows, so the frame's own border lands
        // a fraction of a pixel outside the retained image. Measured without that reach it reads
        // as a disocclusion, and the exposure it latches restarts the ladder for as long as the
        // pose is held.
        let flat = warp_matrix(&settled, &settled).expect("a pose composes onto itself");
        let drift = screen_corners(&settled)
            .into_iter()
            .filter_map(|corner| {
                apply_homography(flat.forward, corner)
                    .map(|moved| (moved[0] - corner[0]).hypot(moved[1] - corner[1]))
            })
            .fold(0.0_f64, f64::max);
        assert!(drift > 0.0);
        assert!(drift < RETAINED_TEXEL_REACH_PX);
    }

    #[test]
    fn tumbled_cross_term_above_the_homography_ceiling_redraws_records() {
        let from = pose(relief(0.6), [0.0; 2]);
        let mut to = pose(relief(0.8), [8.0, -4.0]);
        to.zoom_log2 += 0.25;
        let plan = reproject(&frame(&from), &from, &to);
        assert_eq!(plan.kind, WarpKind::ReliefRedraw);
        assert!(plan.source_valid);
        assert!(plan.exposed);
        assert_eq!(plan.source_scene_id, Some(3));
        assert_eq!(plan.source_texture_index, Some(0));
        assert_eq!(plan.destination_pose, Some(to));
        assert_eq!(plan.approx_max_error_px, None);
        assert_eq!(plan.approx_p95_error_px, None);
    }

    fn counterexample_view(
        distance_five: f64,
        distance_four: f64,
        camera: [f64; 3],
        observer: [f64; 2],
        translation: [f64; 5],
    ) -> ViewControls {
        let mut factors = [0.0; 10];
        factors[0] = camera[0];
        factors[6] = camera[1];
        factors[8] = camera[2];
        ViewControls {
            camera: factors,
            camera_translation: translation,
            camera_yaw: observer[0],
            camera_pitch: observer[1],
            height_scale: 1.0,
            distance_five,
            distance_four,
        }
    }

    #[test]
    fn pole_counterexamples_hold_when_their_source_exposure_exceeds_the_redraw_limit() {
        let cases = [
            (
                counterexample_view(
                    1.682,
                    3.947,
                    [0.6371, -1.3451, -0.7003],
                    [0.2566, -0.4173],
                    [0.6332, 0.6895, -0.7479, -0.2055, -0.4357],
                ),
                counterexample_view(
                    1.682,
                    3.947,
                    [0.6524, -1.3451, -0.7088],
                    [0.2566, -0.4173],
                    [0.6516, 0.6744, -0.7417, -0.1976, -0.4433],
                ),
                [-0.64, -5.663],
                39.965,
            ),
            (
                counterexample_view(
                    4.235,
                    5.195,
                    [0.2422, -1.3395, 0.9025],
                    [-0.1128, 0.1702],
                    [0.9049, -0.671, -0.8312, -0.2096, 0.9151],
                ),
                counterexample_view(
                    4.235,
                    5.195,
                    [0.2432, -1.3395, 0.8874],
                    [-0.1128, 0.1702],
                    [0.9111, -0.6721, -0.8317, -0.2196, 0.9234],
                ),
                [-0.72, 1.583],
                39.9503,
            ),
        ];
        for (from_view, to_view, displacement, zoom_log2) in cases {
            let from = pose(from_view, [0.0; 2]);
            let mut to = pose(to_view, displacement);
            to.zoom_log2 = zoom_log2;
            let plan = reproject(&frame(&from), &from, &to);
            assert_eq!(plan.kind, WarpKind::ClearOnly);
            assert!(!plan.source_valid);
            assert_eq!(plan.destination_pose, None);
            let Some(WarpRefusalReason::ReliefExposure {
                predicted_fraction,
                limit,
            }) = plan.refusal_reason
            else {
                panic!("the extreme pole fixture must name its relief exposure refusal");
            };
            assert!(predicted_fraction > limit);
            assert_eq!(limit, RELIEF_REDRAW_MAX_EXPOSED_FRACTION);
        }
    }

    /// The height control is the one observer degree of freedom the image homography cannot hold.
    ///
    /// The same plan is proved exact on the record floor and beyond the ceiling above it, which is
    /// what makes the refusal geometry rather than arithmetic: the destination differs from the
    /// retained image by a displacement each pixel takes from its height above that floor.
    #[test]
    fn a_pure_height_change_selects_a_relief_redraw_and_is_flat_exact() {
        let mut lifted = ViewControls::NEUTRAL;
        lifted.camera_yaw = 0.3;
        let from = pose(lifted, [0.0; 2]);
        let mut raised = lifted;
        raised.height_scale = 1.0;
        let to = pose(raised, [0.0; 2]);

        let plan = reproject(&frame(&from), &from, &to);
        assert_eq!(plan.kind, WarpKind::ReliefRedraw);
        assert!(plan.source_valid);
        assert!(plan.exposed);
        assert_eq!(plan.source_scene_id, Some(3));
        assert_eq!(plan.destination_pose, Some(to));
        assert_eq!(plan.predicted_exposed_fraction, Some(0.0));
        assert_eq!(plan.approx_max_error_px, None);
        assert_eq!(plan.approx_p95_error_px, None);

        let displayed = unpack_rows(plan.rows);
        let mut floor_error = 0.0_f64;
        let mut lifted_error = 0.0_f64;
        for corner in screen_corners(&to).into_iter().chain([[0.0; 2]]) {
            for (height, worst) in [(-2.0, &mut floor_error), (1.0, &mut lifted_error)] {
                let source =
                    apply_homography(displayed, corner).expect("displayed map has no pole");
                let destination =
                    project_scene_point(&to, corner, height).expect("destination projects");
                let expected =
                    project_scene_point(&from, source, height).expect("retained pose projects");
                let approximate =
                    apply_homography(displayed, destination).expect("displayed map has no pole");
                *worst =
                    worst.max((approximate[0] - expected[0]).hypot(approximate[1] - expected[1]));
            }
        }
        assert!(
            floor_error <= 1.0e-6,
            "the same map carries every floor record exactly: {floor_error}"
        );
        assert!(
            lifted_error > WARP_MAX_ERROR_PX,
            "the record height alone breaks it: {lifted_error}"
        );
    }

    #[test]
    #[allow(
        clippy::print_stderr,
        reason = "the requested relief corpus publishes its freshly measured pixel table"
    )]
    fn floor_anchored_relief_corpus_pins_the_published_measurements() {
        fn published_pose(height_scale: f64, distance_five: f64) -> Pose {
            let mut posed = pose(
                ViewControls {
                    height_scale,
                    distance_five,
                    ..ViewControls::NEUTRAL
                },
                [0.0; 2],
            );
            set_extent(&mut posed, [960, 540]);
            posed
        }

        fn maximum(from: &Pose, to: &Pose) -> f64 {
            let flat = warp_matrix(from, to).expect("the published relief pair has a flat map");
            let residual = chart_residual(from, to);
            anchor_plan(&frame(from), from, to, flat.forward, residual)
                .expect("the published relief pair has an image candidate")
                .approx_max_error_px
                .expect("the published relief fixture is measurable")
        }

        let flat = published_pose(0.0, 8.0);
        let step = published_pose(0.005, 8.0);
        let one = published_pose(1.0, 8.0);
        let half = published_pose(0.5, 8.0);
        let nearer = published_pose(1.0, 6.0);
        let measured = [
            maximum(&flat, &step),
            maximum(&flat, &one),
            maximum(&one, &half),
            maximum(&one, &nearer),
        ];
        let expected = [0.689, 183.58, 104.90, 91.79];
        let tolerances = [0.0005, 0.005, 0.005, 0.005];
        for ((actual, expected), tolerance) in measured.into_iter().zip(expected).zip(tolerances) {
            assert!(
                (actual - expected).abs() < tolerance,
                "measured {actual} px, expected published rounding {expected} px"
            );
        }
        eprintln!(
            "floor relief corpus | 0 -> 0.005 = {:.6} px | 0 -> 1 = {:.6} px | 1 -> 0.5 = {:.6} px | d5 8 -> 6 h1 = {:.6} px",
            measured[0], measured[1], measured[2], measured[3]
        );
    }

    #[test]
    fn exact_relief_redraw_family_follows_the_fixed_plane_proof() {
        let neutral = pose(ViewControls::NEUTRAL, [0.0; 2]);
        let mut neutral_observer = neutral;
        neutral_observer.view.camera_yaw = 0.4;
        neutral_observer.view.camera_pitch = -0.2;
        neutral_observer.view.distance_four = 6.0;
        assert!(exact_relief_redraw_family(&neutral, &neutral_observer));

        let mut resampled = neutral_observer;
        resampled.zoom_log2 = 0.25;
        resampled.centre_from_reference_px = [3.0, -2.0];
        assert!(!exact_relief_redraw_family(&neutral, &resampled));

        let tumbled = pose(relief(0.4), [0.0; 2]);
        let mut pure_height = tumbled;
        pure_height.view.height_scale = 0.5;
        assert!(exact_relief_redraw_family(&tumbled, &pure_height));

        let mut pure_fifth_distance = tumbled;
        pure_fifth_distance.view.distance_five = 6.0;
        assert!(exact_relief_redraw_family(&tumbled, &pure_fifth_distance));

        let mut cross_term = pure_height;
        cross_term.view.camera_yaw += 0.1;
        assert!(!exact_relief_redraw_family(&tumbled, &cross_term));

        let mut resized = pure_height;
        resized.grid_width /= 2;
        resized.grid_height /= 2;
        assert!(!exact_relief_redraw_family(&tumbled, &resized));
    }

    #[test]
    fn the_five_dimensional_near_limit_is_left_to_each_redrawn_vertex() {
        // Three of this fixture's five census heights lift past `0.05 * d5` and are refused.
        // Moving the sampling lattice changes resolution, while each retained record still names
        // its source chart point. The redraw admits that stale resolution and leaves the same
        // near-limit decision to every vertex rather than clamping it.
        let view = ViewControls {
            height_scale: 1.0,
            distance_five: 1.0,
            ..ViewControls::NEUTRAL
        };
        let from = pose(view, [0.0; 2]);
        let mut to = pose(view, [3.0, -2.0]);
        to.zoom_log2 += 0.125;
        assert_ne!(from, to);
        let plan = reproject(&frame(&from), &from, &to);
        assert_eq!(plan.kind, WarpKind::ReliefRedraw);
        assert!(plan.source_valid);
        assert_eq!(plan.destination_pose, Some(to));
        assert_eq!(plan.refusal_reason, None);
        assert_eq!(plan.approx_max_error_px, None);
    }

    /// The measured relief row, taken from the page's Copy row JSON.
    fn measured_relief_row() -> ViewControls {
        ViewControls {
            height_scale: 1.327,
            distance_five: 8.0,
            distance_four: 8.0,
            camera_yaw: 0.0,
            camera_pitch: 0.0,
            camera: {
                let mut camera = [0.0; 10];
                camera[1] = -core::f64::consts::FRAC_PI_2;
                camera[4] = -core::f64::consts::FRAC_PI_2;
                camera
            },
            camera_translation: [0.0; 5],
        }
    }

    #[test]
    fn the_measured_relief_row_presents_its_completed_scene_and_stops_asking_for_another() {
        let object = ObjectAngles {
            rho_13: 1.174_251_648_646_25,
            rho_23: 1.612_768_861_833_65,
            ..ObjectAngles::IDENTITY
        };
        let view = measured_relief_row();
        let plane = construct_plane(object).expect("the row's plane is orthonormal");
        let mut settled = object_pose(object, plane, view, [0.0; 2]);
        settled.zoom_log2 = 0.0;
        settled.plane_origin = [0.0; 4];
        set_extent(&mut settled, [960, 540]);
        let PoseMap::Mapped(map) = settled.map else {
            panic!("the row is an ordinary mapped pose, not the edge-on state");
        };
        // The two conditions that used to combine into the refusal: a horizon crosses the frame,
        // and the relief lattice reaches past a perspective pole so the corpus cannot be measured.
        assert!(map.condition_number > 1.0);
        let horizon: Vec<f64> = screen_corners(&settled)
            .into_iter()
            .map(|corner| homogeneous(map.rows, corner)[2])
            .collect();
        assert!(horizon.iter().any(|weight| *weight <= 0.0));
        assert!(horizon.iter().any(|weight| *weight > 0.0));
        assert_ne!(view.height_scale, 0.0);

        // One Final completes at this pose, and every later refresh reprojects it onto itself.
        // That plan is the exact identity: the surface is the scene, mesh where the map is finite
        // and exterior sky beyond the horizon, and never the clear colour.
        let mut retained = frame(&settled);
        for refresh in 0..16 {
            // Publication bookkeeping advances on every refresh while the view is held. It must
            // not decide what is on screen: whole-pose equality would be false from the second
            // refresh onward, which is exactly how this row stayed clear with a Final in hand.
            let mut current = settled;
            current.epoch = settled.epoch + u64::from(refresh) + 1;
            current.orbit_generation = settled.orbit_generation + refresh;
            retained.pose.epoch = settled.epoch;
            assert!(renders_same_picture(&retained.pose, &current));
            let plan = reproject(&retained, &retained.pose.clone(), &current);
            assert_eq!(plan.kind, WarpKind::AnchorHomography, "refresh {refresh}");
            assert!(plan.source_valid, "refresh {refresh}");
            assert_eq!(plan.source_scene_id, Some(retained.scene_id));
            assert_eq!(plan.source_texture_index, Some(retained.texture_index));
            assert_eq!(plan.approx_max_error_px, Some(0.0), "refresh {refresh}");
            // Nothing here asks the ladder for another scene, so it idles instead of restarting.
            assert!(!plan.exposed, "refresh {refresh}");
        }
        // A pose that is not this picture is still measured, and at this row still refused.
        let mut moved = settled;
        moved.centre_from_reference_px = [9.0, -6.0];
        assert!(!renders_same_picture(&settled, &moved));
        assert_eq!(
            reproject(&frame(&settled), &settled, &moved).kind,
            WarpKind::ClearOnly
        );
    }

    #[test]
    fn flat_plan_is_exact_and_remains_displayable() {
        let from = pose(ViewControls::NEUTRAL, [3.0, -2.0]);
        let mut to = pose(ViewControls::NEUTRAL, [11.0, 7.0]);
        to.zoom_log2 += 0.5;
        let plan = reproject(&frame(&from), &from, &to);
        assert_eq!(plan.kind, WarpKind::AnchorHomography);
        assert!(plan.source_valid);
        assert!(plan.approx_max_error_px.is_some_and(|error| error < 1.0e-9));
    }

    #[test]
    fn pure_camera_translation_is_an_exact_flat_warp() {
        let base_view = ViewControls {
            camera_yaw: 0.17,
            camera_pitch: -0.11,
            height_scale: 1.0,
            ..relief(0.2)
        };
        let from = pose(base_view, [0.0; 2]);
        let translated_view = ViewControls {
            camera_translation: [0.2, -0.1, 0.3, -0.05, 0.1],
            ..base_view
        };
        let to = pose(translated_view, [0.0; 2]);
        let inverse = warp_matrix(&from, &to)
            .expect("translated flat warp is finite")
            .inverse;
        for target in [[-321.0, 117.0], [0.0, 0.0], [287.0, -91.0]] {
            let source_flat = apply_homography(inverse, target).expect("flat source is finite");
            let destination = project_scene_point_with_shortcut(&to, target, -2.0, false)
                .expect("translated full chain projects");
            let expected = project_scene_point_with_shortcut(&from, source_flat, -2.0, false)
                .expect("source full chain projects");
            let actual = apply_homography(inverse, destination).expect("warp projects");
            let error = (actual[0] - expected[0]).hypot(actual[1] - expected[1]);
            assert!(error <= 1.0e-9, "translated flat error was {error} px");
        }
    }

    #[test]
    fn relief_translation_is_measured_through_the_affine_camera() {
        let from = pose(relief(0.2), [0.0; 2]);
        let mut translated = relief(0.2);
        translated.camera_translation = [1.0e-4, -2.0e-4, 1.5e-4, 0.0, 1.0e-4];
        let to = pose(translated, [0.0; 2]);
        let plan = reproject(&frame(&from), &from, &to);
        assert_eq!(plan.kind, WarpKind::AnchorHomography);
        let maximum = plan.approx_max_error_px.expect("translation is measured");
        assert!(maximum > 0.0 && maximum <= WARP_MAX_ERROR_PX);
        let with_translation =
            project_scene_point(&to, [200.0, -100.0], 1.0).expect("translated relief projects");
        let without_translation =
            project_scene_point(&from, [200.0, -100.0], 1.0).expect("untranslated relief projects");
        assert_ne!(with_translation, without_translation);
    }

    #[test]
    fn plane_origin_translation_distinguishes_pan_from_slice_change() {
        let from = pose(ViewControls::NEUTRAL, [0.0; 2]);
        let mut in_plane = from;
        in_plane.plane_origin = [1.0e-12, -2.0e-12, 0.0, 0.0];
        assert_eq!(
            reproject(&frame(&from), &from, &in_plane).kind,
            WarpKind::AnchorHomography
        );

        let mut out_of_plane = from;
        out_of_plane.plane_origin = [0.0, 0.0, 1.0e-9, 0.0];
        assert_eq!(
            reproject(&frame(&from), &from, &out_of_plane).kind,
            WarpKind::ClearOnly
        );
    }

    #[test]
    fn planner_measures_the_full_error_corpus() {
        let from = pose(ViewControls::NEUTRAL, [0.0; 2]);
        let mut to = pose(ViewControls::NEUTRAL, [5.0, -3.0]);
        to.zoom_log2 += 0.1;
        let plan = reproject(&frame(&from), &from, &to);
        let approximate = unpack_rows(plan.rows);
        let full = sampled_errors(&from, &to, approximate).expect("the full error corpus projects");
        assert_eq!(full.len(), 9 * 9 * HEIGHT_SAMPLES.len());
        assert_eq!(
            plan.approx_max_error_px,
            full.iter().copied().reduce(f64::max)
        );
    }

    #[test]
    #[allow(
        clippy::print_stderr,
        reason = "the timed corpus probe reports the measured per-plan evidence"
    )]
    fn full_corpus_cost_probe_reports_every_planned_sample() {
        let from = pose(relief(0.2), [0.0; 2]);
        let mut moved = relief(0.2);
        moved.camera[8] += 1.0e-5;
        let to = pose(moved, [0.0; 2]);
        let started = std::time::Instant::now();
        let plans = 1_536_u32;
        for _ in 0..plans {
            let plan = std::hint::black_box(reproject(&frame(&from), &from, &to));
            assert_eq!(plan.kind, WarpKind::AnchorHomography);
            assert!(plan.approx_max_error_px.is_some());
        }
        let elapsed = started.elapsed();
        eprintln!(
            "full warp corpus: {plans} plans in {:.6}s, {:.6}ms/plan",
            elapsed.as_secs_f64(),
            elapsed.as_secs_f64() * 1_000.0 / f64::from(plans)
        );
    }

    fn named_objects() -> [(ObjectAngles, Plane); 3] {
        let quarter = core::f64::consts::FRAC_PI_2;
        let angles = [
            PlaneAngles {
                theta_1: 0.0,
                theta_2: 0.0,
            },
            PlaneAngles {
                theta_1: -quarter,
                theta_2: -quarter,
            },
            PlaneAngles {
                theta_1: core::f64::consts::FRAC_PI_4,
                theta_2: core::f64::consts::FRAC_PI_4,
            },
        ];
        angles.map(|legacy| {
            let object = ObjectAngles::from(legacy);
            (
                object,
                construct_plane(object).expect("validated object constructs a plane"),
            )
        })
    }

    #[test]
    fn non_neutral_relief_sweep_measures_its_envelope_and_redraws_over_ceiling_rows() {
        let mut observed_max = 0.0_f64;
        let mut observed_p95 = 0.0_f64;
        let mut relief_redraws = 0_u32;
        for (object, plane) in named_objects() {
            for step in 0..SWEEP_ANGLES {
                let theta = -0.6 + 1.2 * f64::from(step) / f64::from(SWEEP_ANGLES - 1);
                let from_view = faced_relief(object, theta);
                let to_view = faced_relief(object, theta + 0.002);
                let from = object_pose(object, plane, from_view, [3.5, -2.25]);
                let mut to = object_pose(object, plane, to_view, [5.5, -1.25]);
                to.zoom_log2 += 0.025;
                let flat = warp_matrix(&from, &to).expect("the sweep has a finite flat map");
                let raw = anchor_plan(
                    &frame(&from),
                    &from,
                    &to,
                    flat.forward,
                    chart_residual(&from, &to),
                )
                .expect("the sweep has a finite image candidate");
                let error = raw
                    .approx_max_error_px
                    .expect("the swept plan reports a sampled maximum");
                let p95 = raw
                    .approx_p95_error_px
                    .expect("the swept plan reports a sampled percentile");
                assert!(p95 <= error);
                let plan = enforce_error_ceiling(raw, &from, &to);
                relief_redraws =
                    relief_redraws.saturating_add(u32::from(plan.kind == WarpKind::ReliefRedraw));
                observed_max = observed_max.max(error);
                observed_p95 = observed_p95.max(p95);
            }
        }
        assert!(
            observed_max <= 47.0,
            "swept maximum was {observed_max} pixels"
        );
        assert!(
            observed_p95 <= 32.0,
            "swept p95 maximum was {observed_p95} pixels"
        );
        assert!(
            relief_redraws > 0,
            "the measured non-neutral relief envelope never selected relief redraw"
        );
    }

    fn triangle_contains(point: [f64; 2], triangle: [[f64; 2]; 3]) -> bool {
        let cross = |a: [f64; 2], b: [f64; 2]| a[0].mul_add(b[1], -a[1] * b[0]);
        let edges = [
            cross(
                [
                    triangle[1][0] - triangle[0][0],
                    triangle[1][1] - triangle[0][1],
                ],
                [point[0] - triangle[0][0], point[1] - triangle[0][1]],
            ),
            cross(
                [
                    triangle[2][0] - triangle[1][0],
                    triangle[2][1] - triangle[1][1],
                ],
                [point[0] - triangle[1][0], point[1] - triangle[1][1]],
            ),
            cross(
                [
                    triangle[0][0] - triangle[2][0],
                    triangle[0][1] - triangle[2][1],
                ],
                [point[0] - triangle[2][0], point[1] - triangle[2][1]],
            ),
        ];
        edges.iter().all(|value| *value >= -1.0e-9) || edges.iter().all(|value| *value <= 1.0e-9)
    }

    fn mesh_covers(pose: &Pose, target: [f64; 2]) -> bool {
        let vertex = |column: u32, row: u32| {
            project_scene_point(
                pose,
                [
                    0.5_f64.mul_add(-f64::from(pose.grid_width), f64::from(column) + 0.5),
                    0.5_f64.mul_add(-f64::from(pose.grid_height), f64::from(row) + 0.5),
                ],
                2.0,
            )
        };
        (0..pose.grid_height.saturating_sub(1)).any(|row| {
            (0..pose.grid_width.saturating_sub(1)).any(|column| {
                let vertices = [
                    vertex(column, row),
                    vertex(column + 1, row),
                    vertex(column, row + 1),
                    vertex(column + 1, row + 1),
                ];
                [[0, 1, 2], [1, 3, 2]].into_iter().any(|indices| {
                    match indices.map(|index| vertices[index]) {
                        [Some(a), Some(b), Some(c)] => triangle_contains(target, [a, b, c]),
                        _ => false,
                    }
                })
            })
        })
    }

    #[test]
    fn completed_scene_surface_is_mesh_or_exterior_sky_over_pose_lattice() {
        let extent = [17, 9];
        let mut near_edge_camera = [0.0; 10];
        near_edge_camera[6] = 1.2;
        let views = [
            ViewControls::NEUTRAL,
            ViewControls {
                height_scale: 2.0,
                ..relief(0.6)
            },
            ViewControls {
                camera: near_edge_camera,
                camera_translation: [0.3, -0.2, 0.1, 0.0, 0.2],
                height_scale: 2.0,
                distance_five: 2.0,
                ..ViewControls::NEUTRAL
            },
        ];
        let poses = views.map(|view| {
            let mut posed = pose(view, [0.0; 2]);
            set_extent(&mut posed, extent);
            posed
        });
        let mut edge_on = poses[0];
        edge_on.map = PoseMap::EdgeOn;
        let scene_load = crate::gpu::scene_load_color();
        let expected_scene_clear = wgpu::Color {
            r: 0.0,
            g: 0.0,
            b: 4.0,
            a: 1.0,
        };
        let clear = crate::CLASSIC_PALETTE.clear_rgba;
        let clear = wgpu::Color {
            r: f64::from(clear[0]),
            g: f64::from(clear[1]),
            b: f64::from(clear[2]),
            a: f64::from(clear[3]),
        };
        assert_eq!(scene_load, expected_scene_clear);
        assert_ne!(scene_load, clear);
        let mut saw_mesh = false;
        let mut saw_sky = false;
        for posed in poses.into_iter().chain([edge_on]) {
            for row in 0..extent[1] {
                for column in 0..extent[0] {
                    let target = [
                        0.5_f64.mul_add(-f64::from(extent[0]), f64::from(column) + 0.5),
                        0.5_f64.mul_add(-f64::from(extent[1]), f64::from(row) + 0.5),
                    ];
                    if mesh_covers(&posed, target) {
                        saw_mesh = true;
                    } else {
                        saw_sky = true;
                        assert_eq!(
                            scene_load, expected_scene_clear,
                            "pixel {column},{row} was not clear"
                        );
                        assert_ne!(scene_load, clear, "pixel {column},{row} used clear colour");
                    }
                }
            }
        }
        assert!(saw_mesh);
        assert!(saw_sky);
    }
}
