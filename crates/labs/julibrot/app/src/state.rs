//! Requested controls and worker-owned HOT/MAIN publication integration.

#[cfg(test)]
use std::cell::Cell;
use std::cell::RefCell;

use ember_camera::{
    Observer, Orientation, Screen, Turn, click, invert_perspective, pan, project,
    reference_displacement, rotate_about, same_image_plane, select_box, zoom_about,
    zoom_about_point,
};
use ember_julibrot_math::{
    Axis4, BigCentre, Homography, MathError, ObjectAngles, Plane, PlaneAngles, Pose, PoseMap,
    PrecisionMode, SEED_AXES, SceneFootprint, ViewControls, plane_to_screen, scene_footprint,
    screen_to_plane,
};
use ember_julibrot_present::PaletteId;
use ember_julibrot_worker::{
    HotState, MIN_MAX_ITER, MainState, NavigationSnapshot, NavigationSubmission, OrbitDisposition,
    OrbitHandle, OrbitReason, OrbitResponseView, ViewerOwner, ViewerState,
};

use crate::camera::{
    CAMERA_PRECISION_BITS, ExactCentre, ExactView, big_centre_from_fixed, centre_to_f64,
    fixed_centre_from_big, fixed_centre_from_f64, object_from_orientation, observer_from_view,
    orientation_from_object, plane_from_orientation, quantize_zoom_delta_quanta,
    quantize_zoom_log2, zoom_log2_from_exponent,
};
use crate::{AppError, SavedView};

/// Initial requested iteration cap; it is a policy, not a delivered fact.
pub const INITIAL_ITERATION_CAP: u32 = 512;

pub const NAVIGATION_PRECISION_BITS: u32 = CAMERA_PRECISION_BITS;

/// The boundary point a fresh whole-set view marks as its zoom target.
pub const SEAHORSE_VALLEY_TARGET: [f64; 4] =
    [0.0, 0.0, -0.743_643_887_037_151, 0.131_825_904_205_33];

/// The `scale` control's ends, in base-two zoom exponent.
///
/// The lower end is a step out from the whole chart rather than zero, so the picture can be
/// pulled back off the edges; the upper end is far past where binary64 gives out, which is the
/// point of holding the centre in the fixed 512-bit camera record.
pub const SCALE_RANGE_LOG2: [f64; 2] = [-2.0, 120.0];

/// A drag whose shorter side is under this many CSS pixels is a click, not a box.
///
/// Without a floor there is no click at all: a pointer that moves one pixel between press and
/// release would zoom by three orders of magnitude, which is the opposite of what the hand meant.
pub const BOX_CLICK_THRESHOLD_PX: f64 = 4.0;

/// Controls retain requested values independently of delayed worker or GPU work.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RequestedControls {
    /// Absolute plane origin `(z.re, z.im, c.re, c.im)`.
    pub plane_origin: [f64; 4],
    /// Desired base-two zoom exponent.
    pub zoom_log2: f64,
    /// Six ordered object angles in radians.
    pub object_angles: ObjectAngles,
    /// Requested orbit and kernel iteration cap.
    pub iteration_cap: u32,
    /// Requested precision policy.
    pub precision_mode: PrecisionMode,
    /// Requested present-owned palette.
    pub palette: PaletteId,
    /// Every VIEW control.
    pub view: ViewControls,
}

impl Default for RequestedControls {
    fn default() -> Self {
        Self {
            plane_origin: [0.0; 4],
            zoom_log2: 0.0,
            object_angles: ObjectAngles::IDENTITY,
            iteration_cap: INITIAL_ITERATION_CAP,
            precision_mode: PrecisionMode::PictureFast,
            palette: PaletteId::Classic,
            view: ViewControls::MANDELBROT_FLAT,
        }
    }
}

/// One preset: a named row of control values and nothing else.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PresetRow {
    /// Stable name shown by the page.
    pub name: &'static str,
    /// Six ordered object angles in radians.
    pub object_angles: ObjectAngles,
    /// Absolute plane origin.
    pub plane_origin: [f64; 4],
    /// Every VIEW control.
    pub view: ViewControls,
}

const QUARTER_TURN: f64 = core::f64::consts::FRAC_PI_2;

/// The relief rows' observer, which is the orientation the retired fixed mount had.
const MANDELBROT_RELIEF_VIEW: ViewControls = ViewControls {
    camera: [
        0.6,
        -QUARTER_TURN,
        0.0,
        0.0,
        -QUARTER_TURN,
        0.0,
        0.0,
        0.0,
        0.97,
        0.0,
    ],
    camera_translation: [0.0; 5],
    camera_yaw: 0.349,
    camera_pitch: 0.262,
    height_scale: 1.0,
    distance_five: 8.0,
    distance_four: 8.0,
};

const JULIA_RELIEF_VIEW: ViewControls = ViewControls {
    camera: [0.6, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.97, 0.0],
    camera_translation: [0.0; 5],
    camera_yaw: 0.349,
    camera_pitch: 0.262,
    height_scale: 1.0,
    distance_five: 8.0,
    distance_four: 8.0,
};

/// The Julia row's constant.
const JULIA_C0: [f64; 2] = [-0.8, 0.156];

/// Every preset, defined once as pure data.
pub const PRESET_ROWS: [PresetRow; 4] = [
    PresetRow {
        name: "Mandelbrot",
        object_angles: ObjectAngles::IDENTITY,
        plane_origin: [0.0; 4],
        view: ViewControls::MANDELBROT_FLAT,
    },
    PresetRow {
        name: "Julia",
        object_angles: ObjectAngles::JULIA,
        plane_origin: [0.0, 0.0, JULIA_C0[0], JULIA_C0[1]],
        view: ViewControls::NEUTRAL,
    },
    PresetRow {
        name: "Mandelbrot relief",
        object_angles: ObjectAngles::IDENTITY,
        plane_origin: [0.0; 4],
        view: MANDELBROT_RELIEF_VIEW,
    },
    PresetRow {
        name: "Julia relief",
        object_angles: ObjectAngles::JULIA,
        plane_origin: [0.0, 0.0, JULIA_C0[0], JULIA_C0[1]],
        view: JULIA_RELIEF_VIEW,
    },
];

/// Returns one preset row by identifier.
#[must_use]
pub fn preset_row(id: u32) -> Option<PresetRow> {
    PRESET_ROWS.get(id as usize).copied()
}

/// Returns the per-axis factor that converts one CSS pixel of the canvas box into render-grid
/// pixels.
///
/// The canvas backing store is the render grid named by its `width`/`height` attributes, while CSS
/// lays the element out at an unrelated size; the device pixel ratio is not a term in either, so it
/// never appears here.
///
/// # Errors
///
/// Returns a math failure for a non-finite or non-positive client rectangle or a zero grid extent.
fn css_to_grid_scale(rect_css: [f64; 2], grid: [u32; 2]) -> Result<[f64; 2], AppError> {
    if !rect_css
        .iter()
        .all(|extent| extent.is_finite() && *extent > 0.0)
    {
        return Err(AppError::Math(
            "canvas client rectangle is not a positive finite size".to_string(),
        ));
    }
    if grid.contains(&0) {
        return Err(AppError::Math("render grid extent is zero".to_string()));
    }
    Ok([
        f64::from(grid[0]) / rect_css[0],
        f64::from(grid[1]) / rect_css[1],
    ])
}

/// Converts a canvas-relative DOM pointer position in CSS pixels into the canvas-centred
/// render-grid pixels with positive y upward that the exact camera requires.
///
/// # Errors
///
/// Returns a math failure for non-finite input, a degenerate client rectangle, or a zero grid.
pub fn anchor_px_up(
    pointer_css: [f64; 2],
    rect_css: [f64; 2],
    grid: [u32; 2],
) -> Result<[f64; 2], AppError> {
    if !pointer_css.iter().all(|value| value.is_finite()) {
        return Err(AppError::Math("pointer position is not finite".to_string()));
    }
    let scale = css_to_grid_scale(rect_css, grid)?;
    Ok([
        (pointer_css[0] - rect_css[0] / 2.0) * scale[0],
        (rect_css[1] / 2.0 - pointer_css[1]) * scale[1],
    ])
}

/// Projects a canvas-centred render-grid offset with positive y upward back onto the DOM position
/// inside the canvas box, in CSS pixels with y downward.
///
/// It is the exact inverse of `anchor_px_up`, and it exists so that one screen point converted to
/// a point on the slice can be drawn again wherever the current map puts it. A crosshair drawn by
/// remembering the pixel it was clicked at is a crosshair that lies the moment the picture moves;
/// a crosshair re-projected from the point it was set on is the only one that can be an accuracy
/// oracle.
///
/// # Errors
///
/// Returns a math failure for non-finite input, a degenerate client rectangle, or a zero grid.
pub fn css_from_anchor_px_up(
    anchor_px_up: [f64; 2],
    rect_css: [f64; 2],
    grid: [u32; 2],
) -> Result<[f64; 2], AppError> {
    if !anchor_px_up.iter().all(|value| value.is_finite()) {
        return Err(AppError::Math("anchor offset is not finite".to_string()));
    }
    let scale = css_to_grid_scale(rect_css, grid)?;
    Ok([
        anchor_px_up[0] / scale[0] + rect_css[0] / 2.0,
        rect_css[1] / 2.0 - anchor_px_up[1] / scale[1],
    ])
}

/// Converts a DOM drag displacement in CSS pixels into render-grid pixels, keeping DOM-down y for
/// the control boundary that flips it.
///
/// # Errors
///
/// Returns a math failure for non-finite input, a degenerate client rectangle, or a zero grid.
pub fn drag_delta_px_down(
    delta_css: [f64; 2],
    rect_css: [f64; 2],
    grid: [u32; 2],
) -> Result<[f64; 2], AppError> {
    if !delta_css.iter().all(|value| value.is_finite()) {
        return Err(AppError::Math(
            "drag displacement is not finite".to_string(),
        ));
    }
    let scale = css_to_grid_scale(rect_css, grid)?;
    Ok([delta_css[0] * scale[0], delta_css[1] * scale[1]])
}

/// Reports whether a drag rectangle is a box selection rather than a click.
#[must_use]
pub fn is_box_selection(box_css: [f64; 2]) -> bool {
    box_css
        .iter()
        .all(|side| side.is_finite() && *side >= BOX_CLICK_THRESHOLD_PX)
}

/// Returns the zoom change that makes a screen box fill the screen without spilling past it.
///
/// The factor is the smaller of the two ratios, so the box fits inside the viewport on its
/// limiting side and the aspect ratio of the picture is untouched; taking the larger one would
/// crop the box the user just drew.
///
/// # Errors
///
/// Returns a math failure for a non-finite or non-positive box or client rectangle.
pub fn box_zoom_delta_log2(box_css: [f64; 2], rect_css: [f64; 2]) -> Result<f64, AppError> {
    if !box_css
        .iter()
        .chain(rect_css.iter())
        .all(|side| side.is_finite() && *side > 0.0)
    {
        return Err(AppError::Math(
            "selection box is not a positive finite size".to_string(),
        ));
    }
    let factor = (rect_css[0] / box_css[0]).min(rect_css[1] / box_css[1]);
    if !factor.is_finite() || factor <= 0.0 {
        return Err(AppError::Math(
            "selection box has no finite zoom factor".to_string(),
        ));
    }
    let delta = factor.log2();
    delta
        .is_finite()
        .then_some(delta)
        .ok_or_else(|| AppError::Math("selection box has no finite zoom factor".to_string()))
}

/// Worker navigation instruction paired with immediately staged visual HOT state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NavigationEdit {
    /// Pointer-anchored zoom in canvas-centred pixels with positive y upward.
    Zoom {
        /// Change in base-two zoom exponent.
        delta_log2: f64,
        /// Pointer position relative to canvas centre.
        anchor_px_up: [f64; 2],
    },
    /// Drag displacement in DOM pixels; the worker receives the converted plane displacement.
    Pan {
        /// Desired-centre change in current pixels along `(u,v)`.
        centre_delta_px: [f64; 2],
    },
    /// A target placed at one screen point, optionally carrying the box's zoom change.
    Target {
        /// Target position relative to canvas centre, in render-grid pixels with `+y` up.
        anchor_px_up: [f64; 2],
        /// Change in base-two zoom exponent; zero for a click.
        delta_log2: f64,
    },
}

/// Result of the mandatory HOT drain and camera-derived plane publication.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HotFrame {
    /// Coherent worker publication.
    pub state: ViewerState,
    /// Corrected hybrid-capable plane derived from MAIN seed axes and HOT angles.
    pub plane: Plane,
    /// Math-owned pose consumed by present's warp planner.
    pub pose: Pose,
}

/// The bit-exact inputs that determine one checked neutral-height map.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ScreenMapKey {
    object: [u64; 6],
    camera: [u64; 10],
    camera_translation: [u64; 5],
    camera_yaw: u64,
    camera_pitch: u64,
    height_scale: u64,
    distance_five: u64,
    distance_four: u64,
    zoom_log2: u64,
    extent: [u32; 2],
}

impl ScreenMapKey {
    fn new(object: ObjectAngles, view: ViewControls, zoom_log2: f64, extent: [u32; 2]) -> Self {
        Self {
            object: object.as_array().map(f64::to_bits),
            camera: view.camera.map(f64::to_bits),
            camera_translation: view.camera_translation.map(f64::to_bits),
            camera_yaw: view.camera_yaw.to_bits(),
            camera_pitch: view.camera_pitch.to_bits(),
            height_scale: view.height_scale.to_bits(),
            distance_five: view.distance_five.to_bits(),
            distance_four: view.distance_four.to_bits(),
            zoom_log2: zoom_log2.to_bits(),
            extent,
        }
    }
}

/// One checked neutral-height map and the exact key that produced it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct CheckedScreenMap {
    key: ScreenMapKey,
    map: PoseMap,
}

/// The bit-exact inputs that determine one rasterized scene footprint.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct SceneFootprintKey {
    object: [u64; 6],
    view: [u64; 20],
    extent: [u32; 2],
}

impl SceneFootprintKey {
    fn new(object: ObjectAngles, view: ViewControls, extent: [u32; 2]) -> Self {
        Self {
            object: object.as_array().map(f64::to_bits),
            view: view.as_array().map(f64::to_bits),
            extent,
        }
    }
}

/// One rasterized footprint and the exact key that produced it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct CheckedSceneFootprint {
    key: SceneFootprintKey,
    footprint: SceneFootprint,
}

/// One worker-owned centre snapshot paired with the app's accumulated request reason.
#[derive(Clone, Debug, PartialEq)]
pub struct ReferenceSubmission {
    /// Exact navigation snapshot released by the owner.
    pub navigation: NavigationSubmission,
    /// Exact point whose orbit will serve that navigation snapshot.
    pub reference_centre: BigCentre,
    /// All reasons coalesced since the preceding released request.
    pub reason: OrbitReason,
}

/// App-facing controller whose navigation authority is its exact camera record.
///
/// Its exact three-entry map and footprint caches use FIFO with promote-on-hit, preserving
/// recently reused refresh keys across a fourth insertion.
#[derive(Debug)]
pub struct ViewerController {
    owner: ViewerOwner,
    camera: ExactView,
    reference_centre: ExactCentre,
    requested: RequestedControls,
    requested_revision: u64,
    checked_plane: Plane,
    checked_screen_maps: RefCell<[Option<CheckedScreenMap>; 3]>,
    checked_scene_footprints: RefCell<[Option<CheckedSceneFootprint>; 3]>,
    #[cfg(test)]
    plane_constructions: u64,
    #[cfg(test)]
    main_state_rebuilds: u64,
    #[cfg(test)]
    map_constructions: Cell<u64>,
    #[cfg(test)]
    footprint_constructions: Cell<u64>,
    #[cfg(test)]
    reference_displacement_calculations: Cell<u64>,
    navigation_centre_f64: [f64; 4],
    staged_hot: HotState,
    staged_main: MainState,
    pending_reason: Option<OrbitReason>,
    pending_reference_centre: Option<(u32, BigCentre)>,
    grid_width: u32,
    crosshair: Option<ExactCentre>,
    grid_extent: [u32; 2],
}

/// Accepted constructor forms for callers that know only width or the complete render extent.
pub trait IntoGridExtent {
    /// Converts the caller's extent into `[width, height]`.
    fn into_grid_extent(self) -> [u32; 2];
}

impl IntoGridExtent for u32 {
    fn into_grid_extent(self) -> [u32; 2] {
        [self, self]
    }
}

impl IntoGridExtent for [u32; 2] {
    fn into_grid_extent(self) -> [u32; 2] {
        self
    }
}

impl ViewerController {
    /// Creates the canonical Mandelbrot owner and requested control state.
    ///
    /// # Errors
    ///
    /// Returns a math error if the canonical preset contract is unavailable.
    pub fn new(grid_extent: impl IntoGridExtent) -> Result<Self, AppError> {
        let grid_extent = grid_extent.into_grid_extent();
        let grid_width = grid_extent[0];
        let requested = RequestedControls::default();
        let origin = requested.plane_origin;
        let centre = fixed_centre_from_f64(origin)?;
        let target = fixed_centre_from_f64(SEAHORSE_VALLEY_TARGET)?;
        let orientation = orientation_from_object(&requested.object_angles)?;
        let plane = plane_from_orientation(&orientation)?;
        let camera = ExactView::new(
            centre,
            quantize_zoom_log2(requested.zoom_log2)?,
            orientation,
        );
        let reference_centre = centre;
        let initial = ViewerState {
            epoch: 0,
            hot: HotState {
                zoom_log2: requested.zoom_log2,
                plane_theta_1: requested.object_angles.rho_13,
                plane_theta_2: requested.object_angles.rho_24,
                centre_from_reference_px: [0.0; 2],
            },
            main: MainState {
                requested_iter_cap: requested.iteration_cap,
                precision_mode: requested.precision_mode as u32,
                palette_id: requested.palette as u32,
                centre_f64: origin,
                plane_axis_a: SEED_AXES[0] as u32,
                plane_axis_b: SEED_AXES[1] as u32,
                plane_origin_f64: origin,
                ..MainState::default()
            },
        };
        let mut owner = ViewerOwner::new(initial);
        let snapshot = navigation_snapshot(&camera, &reference_centre, plane, grid_extent)?;
        let generation = owner
            .replace_and_stage_navigation_snapshot(snapshot, &initial.hot, &initial.main)
            .map_err(owner_error)?;
        let staged = owner.staged_snapshot();
        debug_assert_eq!(generation, 1);
        Ok(Self {
            owner,
            camera,
            reference_centre,
            requested,
            requested_revision: 0,
            checked_plane: plane,
            checked_screen_maps: RefCell::new([None; 3]),
            checked_scene_footprints: RefCell::new([None; 3]),
            #[cfg(test)]
            plane_constructions: 1,
            #[cfg(test)]
            main_state_rebuilds: 0,
            #[cfg(test)]
            map_constructions: Cell::new(0),
            #[cfg(test)]
            footprint_constructions: Cell::new(0),
            #[cfg(test)]
            reference_displacement_calculations: Cell::new(1),
            navigation_centre_f64: origin,
            staged_hot: staged.hot,
            staged_main: staged.main,
            pending_reason: Some(OrbitReason::INITIAL),
            pending_reference_centre: None,
            grid_width,
            crosshair: Some(target),
            grid_extent,
        })
    }

    /// Returns requested controls without consulting delayed delivered state.
    #[must_use]
    pub const fn requested(&self) -> RequestedControls {
        self.requested
    }

    /// Returns the serial of the last bit-distinct requested picture state.
    #[must_use]
    pub const fn requested_revision(&self) -> u64 {
        self.requested_revision
    }

    /// Returns the checked plane cached for the current object angles.
    #[must_use]
    pub const fn checked_plane(&self) -> Plane {
        self.checked_plane
    }

    /// Returns the downstream worker publisher for the facts reader.
    #[cfg(target_arch = "wasm32")]
    #[must_use]
    pub(crate) const fn owner(&self) -> &ViewerOwner {
        &self.owner
    }

    /// Retains the precision marker as a downstream worker concern at constant camera width.
    ///
    /// # Errors
    ///
    /// Returns a refusal for a zero edit budget.
    pub fn configure_navigation_precision(
        &mut self,
        _mode: PrecisionMode,
        edit_budget: u32,
    ) -> Result<u32, AppError> {
        if edit_budget == 0 {
            return Err(AppError::Math(
                "navigation edit budget must be nonzero".to_string(),
            ));
        }
        Ok(self.owner.latest_requested_generation())
    }

    /// Reports whether one coalesced navigation submission is waiting.
    #[must_use]
    pub fn navigation_pending_depth(&self) -> u32 {
        self.owner.navigation_pending_depth()
    }

    /// Returns the generation assigned to the latest requested navigation state.
    #[must_use]
    pub const fn latest_requested_generation(&self) -> u32 {
        self.owner.latest_requested_generation()
    }

    /// Returns the desired authoritative centre without consuming a pending submission.
    #[must_use]
    pub fn navigation_centre(&self) -> Option<BigCentre> {
        big_centre_from_fixed(&self.camera.centre).ok()
    }

    /// Returns the plane basis used by authoritative navigation.
    #[must_use]
    pub fn navigation_plane(&self) -> Option<Plane> {
        plane_from_orientation(&self.camera.orientation).ok()
    }

    /// Returns the centre against which the current HOT displacement is expressed.
    #[must_use]
    pub fn reference_centre(&self) -> Option<BigCentre> {
        big_centre_from_fixed(&self.reference_centre).ok()
    }

    /// Returns the last published MAIN record without advancing its epoch.
    #[must_use]
    pub const fn published_main(&self) -> MainState {
        self.owner.snapshot().main
    }

    #[cfg(test)]
    const fn published_hot(&self) -> HotState {
        self.owner.snapshot().hot
    }

    /// Accepts the latest navigation selection without installing a reference orbit.
    #[must_use]
    pub fn accept_navigation_without_orbit(
        &mut self,
        generation: u32,
        centre_revision: u32,
    ) -> bool {
        self.owner
            .accept_navigation_without_orbit(generation, centre_revision)
    }

    /// Accepts the latest navigation selection under a compatible reference lease.
    #[must_use]
    pub fn accept_navigation_with_orbit(
        &mut self,
        generation: u32,
        centre_revision: u32,
        orbit_id: u32,
        orbit_length: u32,
        precision_bits: u32,
    ) -> bool {
        self.owner.accept_navigation_with_orbit(
            generation,
            centre_revision,
            orbit_id,
            orbit_length,
            precision_bits,
        )
    }

    /// Stages one latest-generation orbit and its accepted-reference displacement.
    #[must_use]
    pub fn accept_reference_orbit(
        &mut self,
        response: &OrbitResponseView,
        handle: OrbitHandle,
        reference_shift_px: [f64; 2],
    ) -> OrbitDisposition {
        self.owner
            .accept_orbit(response, handle, reference_shift_px)
    }

    /// Converts DOM-down drag input through the camera observer and stages it immediately.
    ///
    /// # Errors
    ///
    /// Returns a math failure for non-finite input or result.
    fn drag_pan(&mut self, delta_dom: [f64; 2]) -> Result<NavigationEdit, AppError> {
        if !delta_dom.iter().all(|component| component.is_finite()) {
            return Err(AppError::Math("drag input is not finite".to_string()));
        }
        self.pan_between([0.0; 2], [delta_dom[0], -delta_dom[1]])?;
        // Keep the displacement readout of the centre-relative entry.
        Ok(NavigationEdit::Pan {
            centre_delta_px: [-delta_dom[0], delta_dom[1]],
        })
    }

    /// Keep the point under the first ray beneath the second. Both positions
    /// are centred full-grid pixels, with positive y upwards.
    ///
    /// # Errors
    ///
    /// Refuses a missing base-plane intersection, an unrepresentable offset
    /// or a rejected publication before committing the new camera.
    pub fn pan_between(
        &mut self,
        from: [f64; 2],
        to: [f64; 2],
    ) -> Result<NavigationEdit, AppError> {
        let screen = self.camera_screen()?;
        let observer = observer_from_view(&self.camera, &self.requested.view)?;
        let origin = Self::intersect(&observer, screen, from)?;
        let dragged = Self::intersect(&observer, screen, to)?;
        // Round each endpoint to the fixed camera separately so a common
        // endpoint cancels exactly when a gesture is subdivided.
        let mut next = self.camera;
        pan(&mut next, screen, dragged[0], dragged[1]).map_err(AppError::from)?;
        pan(&mut next, screen, -origin[0], -origin[1]).map_err(AppError::from)?;
        self.stage_camera_view(&next)?;
        self.note_requested_change();
        self.add_reason(OrbitReason::CENTRE_THRESHOLD);
        let centre_delta_px = [origin[0] - dragged[0], origin[1] - dragged[1]];
        Ok(NavigationEdit::Pan { centre_delta_px })
    }

    /// Stores one screen point as a point on the slice, without moving the picture.
    ///
    /// A click is not a navigation edit. The point under the pointer is converted once, through
    /// the camera observer and exact view, into the fixed-width point of the slice it names; the
    /// picture does not move and no reference orbit is
    /// asked for. Everything else about the crosshair follows from that one conversion: it is
    /// re-projected for drawing, it rides along under a pan because the point did not move, and it
    /// is the anchor every later zoom is taken about.
    ///
    /// # Errors
    ///
    /// Returns a math failure for non-finite input or unconfigured navigation.
    pub fn set_crosshair(&mut self, anchor_px_up: [f64; 2]) -> Result<(), AppError> {
        if !anchor_px_up.iter().all(|component| component.is_finite()) {
            return Err(AppError::Math("crosshair input is not finite".to_string()));
        }
        let base_plane_px = self.base_plane_pixel(anchor_px_up)?;
        self.crosshair = Some(
            click(&self.camera, self.camera_screen()?, base_plane_px).map_err(AppError::from)?,
        );
        Ok(())
    }

    /// Forgets the stored point, so later zooms are taken about the screen centre again.
    pub const fn clear_crosshair(&mut self) {
        self.crosshair = None;
    }

    /// Returns the stored point's offset from the current centre in render-grid pixels, `+y` up.
    ///
    /// This is the projection: it is recomputed from the point and the current map every time it
    /// is asked for, so a pan, a zoom, or an accepted reference all move the drawn crosshair with
    /// the feature it was set on rather than leaving it behind.
    #[must_use]
    pub fn crosshair_plane_px(&self) -> Option<[f64; 2]> {
        let target = self.crosshair.as_ref()?;
        let plane_offset = project(&self.camera, self.camera_screen().ok()?, target)
            .ok()
            .flatten()?;
        let map = self.mapped_screen_map(self.grid_extent).ok()?;
        plane_to_screen(&map, plane_offset).ok()
    }

    /// Returns the fixed camera width used to hold the stored point.
    #[must_use]
    pub fn crosshair_precision_bits(&self) -> Option<u32> {
        self.crosshair.as_ref().map(|_| CAMERA_PRECISION_BITS)
    }

    /// Returns the finite mirror of the stored point, for the facts overlay only.
    #[must_use]
    pub fn crosshair_centre_f64(&self) -> Option<[f64; 4]> {
        centre_to_f64(self.crosshair.as_ref()?).ok()
    }

    pub(crate) fn crosshair(&self) -> Option<BigCentre> {
        big_centre_from_fixed(self.crosshair.as_ref()?).ok()
    }

    /// Translates the picture by a DOM drag displacement, leaving the stored point where it is.
    ///
    /// # Errors
    ///
    /// Returns a math failure for non-finite input or result.
    pub fn pan_px(&mut self, delta_dom: [f64; 2]) -> Result<NavigationEdit, AppError> {
        self.drag_pan(delta_dom)
    }

    /// Changes the zoom about the stored point, or about the screen centre when none is stored.
    ///
    /// # Errors
    ///
    /// Returns a math failure for non-finite input or result, or a typed owner refusal.
    pub fn zoom_about_crosshair(&mut self, delta_log2: f64) -> Result<NavigationEdit, AppError> {
        let anchor_px_up = self.crosshair_plane_px().unwrap_or([0.0; 2]);
        let target = self.crosshair;
        let delta_quanta = quantize_zoom_delta_quanta(delta_log2)?;
        let delta_log2 = self.apply_zoom_quanta(delta_quanta, target.as_ref())?;
        Ok(NavigationEdit::Zoom {
            delta_log2,
            anchor_px_up,
        })
    }

    /// Fits two centred render-grid box corners with the camera's quantised containing exponent.
    ///
    /// # Errors
    ///
    /// Returns a typed camera or publication refusal for invalid corners or an empty selection.
    pub fn zoom_box(
        &mut self,
        first_corner_px: [f64; 2],
        second_corner_px: [f64; 2],
    ) -> Result<NavigationEdit, AppError> {
        let first = self.base_plane_pixel(first_corner_px)?;
        let second = self.base_plane_pixel(second_corner_px)?;
        let mut next = self.camera;
        select_box(&mut next, first, second, self.camera_screen()?).map_err(AppError::from)?;
        self.stage_camera_view(&next)?;
        self.crosshair = Some(next.centre);
        let zoom_log2 = zoom_log2_from_exponent(next.exponent);
        let delta_log2 = zoom_log2 - self.requested.zoom_log2;
        self.requested.zoom_log2 = zoom_log2;
        self.note_requested_change();
        self.add_reason(OrbitReason::ZOOM_THRESHOLD.union(OrbitReason::CENTRE_THRESHOLD));
        Ok(NavigationEdit::Target {
            anchor_px_up: [
                f64::midpoint(first_corner_px[0], second_corner_px[0]),
                f64::midpoint(first_corner_px[1], second_corner_px[1]),
            ],
            delta_log2,
        })
    }

    /// Moves the `scale` control to an absolute zoom exponent, about the stored point.
    ///
    /// # Errors
    ///
    /// Returns a math failure outside the control's own ends, or a typed owner refusal.
    pub fn set_zoom_log2(&mut self, zoom_log2: f64) -> Result<NavigationEdit, AppError> {
        if !zoom_log2.is_finite()
            || zoom_log2 < SCALE_RANGE_LOG2[0]
            || zoom_log2 > SCALE_RANGE_LOG2[1]
        {
            return Err(AppError::Math(format!(
                "scale {zoom_log2} is outside the control range"
            )));
        }
        let exponent = quantize_zoom_log2(zoom_log2)?;
        let delta_quanta = exponent
            .quanta()
            .checked_sub(self.camera.exponent.quanta())
            .ok_or_else(|| AppError::Math("scale delta exceeded integer range".to_string()))?;
        let anchor_px_up = self.crosshair_plane_px().unwrap_or([0.0; 2]);
        let target = self.crosshair;
        let delta_log2 = self.apply_zoom_quanta(delta_quanta, target.as_ref())?;
        Ok(NavigationEdit::Zoom {
            delta_log2,
            anchor_px_up,
        })
    }

    /// Requests a new reference at one deterministic pixel of a completed refinement level.
    ///
    /// The navigation centre stays fixed. Only the orbit point moves, so the next perturbation
    /// uniform carries the centre-minus-reference displacement needed to sample the same view.
    ///
    /// # Errors
    ///
    /// Returns a typed refusal for an invalid extent/index, observer inversion, fixed arithmetic,
    /// or generation exhaustion.
    pub fn request_reference_for_pixel(
        &mut self,
        index: u32,
        grid_extent: [u32; 2],
    ) -> Result<u32, AppError> {
        let [width, height] = grid_extent;
        let active_len = width
            .checked_mul(height)
            .filter(|length| *length > 0 && index < *length)
            .ok_or_else(|| {
                AppError::Math("reference sample index is outside its grid".to_string())
            })?;
        debug_assert!(active_len > index);
        let column = index % width;
        let row = index / width;
        let anchor = [
            0.5f64.mul_add(-f64::from(width), f64::from(column) + 0.5),
            0.5f64.mul_add(-f64::from(height), f64::from(row) + 0.5),
        ];
        let screen = Screen::new(width, height).map_err(AppError::from)?;
        let base_plane_px = self.base_plane_pixel_on(screen, anchor)?;
        let point = click(&self.camera, screen, base_plane_px).map_err(AppError::from)?;
        let generation = self.stage_camera_navigation()?;
        self.pending_reference_centre = Some((generation, big_centre_from_fixed(&point)?));
        self.add_reason(OrbitReason::CENTRE_THRESHOLD);
        Ok(generation)
    }

    /// Stages all six ordered object angles without resetting other HOT controls.
    ///
    /// # Errors
    ///
    /// Returns a math failure when an angle is non-finite or outside its range.
    pub fn set_object_angles(&mut self, angles: ObjectAngles) -> Result<(), AppError> {
        if !angles.is_valid() {
            return Err(AppError::Math("object angles are not valid".to_string()));
        }
        let orientation = orientation_from_object(&angles)?;
        if orientation == self.camera.orientation {
            return Ok(());
        }
        let canonical_angles = object_from_orientation(&orientation)?;
        let checked_plane = plane_from_orientation(&orientation)?;
        let plane_preserving =
            same_image_plane(&self.camera.orientation, &orientation).map_err(AppError::from)?;
        let deltas = orientation_delta(&self.camera.orientation, &orientation)?;
        let mut next = self.camera;
        // Julibrot rotates its object chart about the view centre. The downstream screen map
        // accounts for an in-plane chart turn; anchoring here at a target would move the picture.
        rotate_about(&mut next, self.camera_screen()?, [0.0; 2], &deltas)
            .map_err(AppError::from)?;
        let next_crosshair = if plane_preserving {
            self.crosshair
        } else {
            None
        };
        let mut candidate = self.owner.staged_snapshot();
        candidate.hot.plane_theta_1 = canonical_angles.rho_13;
        candidate.hot.plane_theta_2 = canonical_angles.rho_24;
        self.stage_camera_view_with_publication(&next, checked_plane, &candidate)?;

        self.crosshair = next_crosshair;
        self.requested.object_angles = canonical_angles;
        #[cfg(test)]
        {
            self.plane_constructions = self.plane_constructions.saturating_add(1);
        }
        self.add_reason(OrbitReason::CENTRE_THRESHOLD);
        self.note_requested_change();
        Ok(())
    }

    /// Updates the two legacy plane-angle aliases while preserving the other object factors.
    ///
    /// # Errors
    ///
    /// Returns the same typed failure as [`Self::set_object_angles`].
    pub fn set_plane_angles(&mut self, angles: PlaneAngles) -> Result<(), AppError> {
        self.set_object_angles(ObjectAngles {
            rho_13: angles.theta_1,
            rho_24: angles.theta_2,
            ..self.requested.object_angles
        })
    }

    /// Moves the absolute plane origin, resetting the centre to it and preserving cap, palette,
    /// and every VIEW control.
    ///
    /// This is MAIN work: a new origin selects different samples and needs a new reference orbit,
    /// which is exactly the publication the retired preset selection performed.
    ///
    /// # Errors
    ///
    /// Returns a typed math or centre-revision overflow failure.
    pub fn set_plane_origin(&mut self, origin: [f64; 4]) -> Result<(), AppError> {
        if !origin.iter().all(|value| value.is_finite()) {
            return Err(AppError::Math("plane origin is not finite".to_string()));
        }
        if f64_bits_eq(origin, self.requested.plane_origin) {
            return Ok(());
        }
        let mut requested = self.requested;
        requested.plane_origin = origin;
        requested.zoom_log2 = 0.0;
        let angles = requested.object_angles;
        let hot = HotState {
            zoom_log2: 0.0,
            plane_theta_1: angles.rho_13,
            plane_theta_2: angles.rho_24,
            centre_from_reference_px: [0.0; 2],
        };
        let staged = self.owner.staged_snapshot();
        let main = MainState {
            generation_applied: 0,
            centre_revision: staged.main.centre_revision,
            centre_f64: origin,
            plane_axis_a: SEED_AXES[0] as u32,
            plane_axis_b: SEED_AXES[1] as u32,
            plane_origin_f64: origin,
            orbit_length: 0,
            orbit_id: 0,
            precision_bits: 0,
            reference_shift_px: [0.0; 2],
            ..staged.main
        };
        let plane = self.checked_plane;
        let centre = fixed_centre_from_f64(origin)?;
        let next = ExactView::new(centre, quantize_zoom_log2(0.0)?, self.camera.orientation);
        let candidate = ViewerState {
            hot,
            main,
            ..staged
        };
        self.replace_camera_context_with_publication(&next, &centre, plane, &candidate)?;

        self.requested = requested;
        #[cfg(test)]
        {
            self.main_state_rebuilds = self.main_state_rebuilds.saturating_add(1);
        }
        self.pending_reason = Some(OrbitReason::INITIAL);
        self.pending_reference_centre = None;
        self.note_requested_change();
        Ok(())
    }

    /// Installs an authoritative centre as its own reference, preserving every other control.
    ///
    /// Loading a saved view is the one edit that names a centre outright rather than nudging the
    /// one already there, so it configures navigation the way a new plane origin does; the loaded
    /// centre becomes the reference too, since no orbit computed elsewhere is valid at it.
    ///
    /// # Errors
    ///
    /// Returns a typed math or owner refusal for an invalid plane, scale, or centre.
    pub fn set_centre(&mut self, centre: &BigCentre) -> Result<(), AppError> {
        let centre = fixed_centre_from_big(centre)?;
        if self.camera.centre == centre && self.reference_centre == centre {
            return Ok(());
        }
        let plane = self.checked_plane;
        let next = ExactView::new(centre, self.camera.exponent, self.camera.orientation);
        self.replace_camera_context(&next, &centre, plane)?;
        self.add_reason(OrbitReason::CENTRE_THRESHOLD);
        self.note_requested_change();
        Ok(())
    }

    /// Applies a complete stored row as one bit-filtered transaction.
    ///
    /// Pose-only changes stage no navigation. A changed centre or scale configures navigation
    /// once, and a slice change additionally retires the old orbit metadata before that one
    /// navigation request is released.
    ///
    /// # Errors
    ///
    /// Returns a typed math, owner, or epoch refusal without applying an invalid row.
    #[allow(
        clippy::too_many_lines,
        reason = "validation, bit comparison, staging, and the single navigation decision stay one transaction"
    )]
    pub fn apply_saved_view(&mut self, row: &SavedView) -> Result<(), AppError> {
        let requested_object = crate::saved::saved_object_angles(row);
        let origin = row.origin;
        let view = crate::saved::saved_view_controls(row);
        let requested_zoom_log2 = row.zoom_log2;
        if !requested_object.is_valid() {
            return Err(AppError::Math(
                "saved object angles are not valid".to_string(),
            ));
        }
        if !origin.iter().all(|value| value.is_finite()) {
            return Err(AppError::Math(
                "saved plane origin is not finite".to_string(),
            ));
        }
        if !view.is_valid() {
            return Err(AppError::Math(
                "saved VIEW controls are not valid".to_string(),
            ));
        }
        if !requested_zoom_log2.is_finite()
            || requested_zoom_log2 < SCALE_RANGE_LOG2[0]
            || requested_zoom_log2 > SCALE_RANGE_LOG2[1]
        {
            return Err(AppError::Math(format!(
                "saved scale {requested_zoom_log2} is outside the control range"
            )));
        }
        let orientation = orientation_from_object(&requested_object)?;
        let object = object_from_orientation(&orientation)?;
        let exponent = quantize_zoom_log2(requested_zoom_log2)?;
        let zoom_log2 = zoom_log2_from_exponent(exponent);
        let centre = fixed_centre_from_big(&crate::saved::saved_centre(row)?)?;
        let target = crate::saved::saved_target(row)?
            .as_ref()
            .map(fixed_centre_from_big)
            .transpose()?;

        let object_changed = orientation != self.camera.orientation;
        let origin_changed = !f64_bits_eq(origin, self.requested.plane_origin);
        let view_changed = !f64_bits_eq(view.as_array(), self.requested.view.as_array());
        let zoom_changed = exponent != self.camera.exponent;
        let centre_changed = self.camera.centre != centre || self.reference_centre != centre;
        let target_changed = self.crosshair != target;
        if !object_changed
            && !origin_changed
            && !view_changed
            && !zoom_changed
            && !centre_changed
            && !target_changed
        {
            return Ok(());
        }

        let checked_plane = if object_changed {
            plane_from_orientation(&orientation)?
        } else {
            self.checked_plane
        };
        let plane_preserving =
            same_image_plane(&self.camera.orientation, &orientation).map_err(AppError::from)?;
        // Plane origin is fractal-domain state rather than part of `View`. Treat every changed
        // origin as a new slice so no rounded chart calculation can govern the exact record.
        let slice_changed = !plane_preserving || origin_changed;
        let navigation_changed = slice_changed || centre_changed || zoom_changed || object_changed;

        let mut requested = self.requested;
        if object_changed {
            requested.object_angles = object;
        }
        if origin_changed {
            requested.plane_origin = origin;
        }
        if view_changed {
            requested.view = view;
        }
        if zoom_changed {
            requested.zoom_log2 = zoom_log2;
        }

        let mut candidate = self.owner.staged_snapshot();
        if object_changed || zoom_changed {
            if zoom_changed {
                candidate.hot.zoom_log2 = zoom_log2;
            }
            if object_changed {
                candidate.hot.plane_theta_1 = object.rho_13;
                candidate.hot.plane_theta_2 = object.rho_24;
            }
        }

        if origin_changed || slice_changed {
            candidate.main.plane_origin_f64 = origin;
            if slice_changed {
                candidate.main.generation_applied = 0;
                candidate.main.orbit_length = 0;
                candidate.main.orbit_id = 0;
                candidate.main.precision_bits = 0;
                candidate.main.reference_shift_px = [0.0; 2];
            }
        }

        if navigation_changed {
            let next = ExactView::new(centre, exponent, orientation);
            self.replace_camera_context_with_publication(
                &next,
                &centre,
                checked_plane,
                &candidate,
            )?;
            self.pending_reference_centre = None;
            self.pending_reason = Some(if slice_changed {
                OrbitReason::INITIAL
            } else if centre_changed {
                OrbitReason::CENTRE_THRESHOLD
            } else {
                OrbitReason::ZOOM_THRESHOLD
            });
        }
        self.requested = requested;
        self.crosshair = target;
        #[cfg(test)]
        {
            if object_changed {
                self.plane_constructions = self.plane_constructions.saturating_add(1);
            }
            if slice_changed {
                self.main_state_rebuilds = self.main_state_rebuilds.saturating_add(1);
            }
        }
        if object_changed || origin_changed || view_changed || navigation_changed {
            self.note_requested_change();
        }
        Ok(())
    }

    /// Stages an iteration request without changing the last delivered value.
    ///
    /// # Errors
    ///
    /// Returns a worker wall for values below the minimum request cap.
    pub fn set_iteration_cap(&mut self, max_iter: u32) -> Result<(), AppError> {
        if max_iter < MIN_MAX_ITER {
            return Err(AppError::Worker(format!(
                "iteration cap {max_iter} is below minimum {MIN_MAX_ITER}"
            )));
        }
        if self.requested.iteration_cap == max_iter {
            return Ok(());
        }
        let mut requested = self.requested;
        requested.iteration_cap = max_iter;
        let mut candidate = self.owner.staged_snapshot();
        candidate.main.requested_iter_cap = max_iter;
        self.stage_camera_navigation_with_publication(&candidate)?;

        self.requested = requested;
        self.add_reason(OrbitReason::MAX_ITER_CHANGE);
        self.note_requested_change();
        Ok(())
    }

    /// Stages a precision-policy change as incompatible MAIN work.
    ///
    /// # Errors
    ///
    /// Returns the owner's typed navigation or epoch refusal.
    pub fn set_precision_mode(&mut self, precision_mode: PrecisionMode) -> Result<(), AppError> {
        if self.requested.precision_mode == precision_mode {
            return Ok(());
        }
        let mut requested = self.requested;
        requested.precision_mode = precision_mode;
        let mut candidate = self.owner.staged_snapshot();
        candidate.main.precision_mode = precision_mode as u32;
        self.stage_camera_navigation_with_publication(&candidate)?;

        self.requested = requested;
        self.add_reason(OrbitReason::PRECISION_MODE_CHANGE);
        self.note_requested_change();
        Ok(())
    }

    /// Stages one of present's exact palette identifiers.
    ///
    /// # Errors
    ///
    /// Returns epoch exhaustion when the full worker-owned record can no longer synchronize.
    pub fn set_palette(&mut self, palette: PaletteId) -> Result<(), AppError> {
        if self.requested.palette == palette {
            return Ok(());
        }
        self.synchronize_shadow()?;
        self.requested.palette = palette;
        let mut main = self.staged_main;
        main.palette_id = palette as u32;
        self.staged_main = main;
        self.owner.stage_main(main);
        self.note_requested_change();
        Ok(())
    }

    /// Stages every VIEW control without touching the fractal plane.
    ///
    /// # Errors
    ///
    /// Returns a math failure when a control is non-finite or outside its range.
    pub fn set_view_controls(&mut self, view: ViewControls) -> Result<(), AppError> {
        if !view.is_valid() {
            return Err(AppError::Math(
                "a VIEW control is not finite or is outside its range".to_string(),
            ));
        }
        if f64_bits_eq(view.as_array(), self.requested.view.as_array()) {
            return Ok(());
        }
        self.requested.view = view;
        self.note_requested_change();
        Ok(())
    }

    /// Applies one preset row through the same paths a user's own movement reaches.
    ///
    /// # Errors
    ///
    /// Returns the typed failure of whichever staged control refused.
    pub fn apply_preset(&mut self, row: PresetRow) -> Result<(), AppError> {
        let saved = crate::saved::saved_view_from_preset(row)?;
        self.apply_saved_view(&saved)
    }

    /// Performs the mandatory HOT drain and constructs the current math pose.
    ///
    /// # Errors
    ///
    /// Returns a typed axis, plane, extent, or time failure.
    pub fn drain_hot(&mut self, grid_extent: [u32; 2]) -> Result<HotFrame, AppError> {
        if grid_extent[0] == 0 || grid_extent[1] == 0 || !self.requested.view.is_valid() {
            return Err(AppError::Math(
                "pose extent or VIEW control is invalid".to_string(),
            ));
        }
        let state = self.owner.drain_hot();
        if self.owner.epoch_exhausted() {
            return Err(AppError::EpochExhausted);
        }
        if state.hot.zoom_log2.to_bits() != self.requested.zoom_log2.to_bits() {
            return Err(AppError::Math(
                "HOT zoom disagrees with the requested zoom".to_string(),
            ));
        }
        // The worker record still carries the seed-axis words; no control selects axes, so the
        // app pins them and refuses a record that disagrees rather than drawing a different plane.
        if axis(state.main.plane_axis_a)? != SEED_AXES[0]
            || axis(state.main.plane_axis_b)? != SEED_AXES[1]
        {
            return Err(AppError::Math(
                "the owner record names seed axes the lab no longer has".to_string(),
            ));
        }
        let object = self.requested.object_angles;
        let plane = self.checked_plane;
        let map = self.screen_map(grid_extent)?;
        let displacement_scale = f64::from(grid_extent[0]) / f64::from(self.grid_width);
        let pose = Pose {
            epoch: state.epoch,
            orbit_generation: state.main.generation_applied,
            plane,
            object,
            plane_origin: self.requested.plane_origin,
            zoom_log2: state.hot.zoom_log2,
            view: self.requested.view,
            grid_width: grid_extent[0],
            grid_height: grid_extent[1],
            map,
            centre_from_reference_px: state
                .hot
                .centre_from_reference_px
                .map(|value| value * displacement_scale),
        };
        self.staged_hot = state.hot;
        self.staged_main = state.main;
        Ok(HotFrame { state, plane, pose })
    }

    /// Performs an infallible MAIN drain and checks only the impossible epoch wall.
    ///
    /// # Errors
    ///
    /// Returns epoch exhaustion after the worker owner freezes publication.
    pub fn drain_main(&mut self) -> Result<ViewerState, AppError> {
        let state = self.owner.drain_main();
        if self.owner.epoch_exhausted() {
            Err(AppError::EpochExhausted)
        } else {
            self.staged_hot = state.hot;
            self.staged_main = state.main;
            Ok(state)
        }
    }

    /// Releases one newest exact centre snapshot and its coalesced request reason.
    pub fn take_reference_submission(&mut self) -> Option<ReferenceSubmission> {
        let navigation = self.owner.take_navigation_submission()?;
        let reference_centre = self
            .pending_reference_centre
            .take()
            .filter(|(generation, _)| *generation == navigation.generation)
            .map_or_else(|| navigation.centre.clone(), |(_, centre)| centre);
        let reason = self
            .pending_reason
            .take()
            .unwrap_or(OrbitReason::CENTRE_THRESHOLD);
        Some(ReferenceSubmission {
            navigation,
            reference_centre,
            reason,
        })
    }

    /// Marks a worker response terminal so a coalesced successor may be released.
    #[must_use]
    pub fn finish_reference_submission(&mut self, generation: u32) -> bool {
        self.owner.finish_navigation_submission(generation)
    }

    /// Publishes the camera's projection context after accepting the exact matching reference.
    ///
    /// # Errors
    ///
    /// Returns a typed math refusal for an incompatible centre, plane, scale, or extent.
    pub fn configure_navigation_context(
        &mut self,
        centre: &BigCentre,
        reference_centre: &BigCentre,
        plane: Plane,
    ) -> Result<(), AppError> {
        let centre = fixed_centre_from_big(centre)?;
        let reference_centre = fixed_centre_from_big(reference_centre)?;
        let next = ExactView::new(centre, self.camera.exponent, self.camera.orientation);
        let camera_plane = plane_from_orientation(&next.orientation)?;
        if plane != camera_plane {
            return Err(AppError::Math(
                "accepted worker plane disagrees with the exact camera record".to_string(),
            ));
        }
        let snapshot = self.navigation_snapshot(&next, &reference_centre, camera_plane)?;
        self.owner.configure_navigation_snapshot(&snapshot);
        let staged = self.owner.staged_snapshot();
        self.camera = next;
        self.reference_centre = reference_centre;
        self.checked_plane = camera_plane;
        self.navigation_centre_f64 = snapshot.centre_f64;
        self.staged_hot = staged.hot;
        self.staged_main = staged.main;
        Ok(())
    }

    /// Projects a new accepted reference from the preceding reference through the camera record.
    ///
    /// # Errors
    ///
    /// Returns a fixed-width conversion, screen, or exact projection refusal.
    pub fn reference_shift_px(
        &self,
        old_reference: &BigCentre,
        new_reference: &BigCentre,
        grid_extent: [u32; 2],
    ) -> Result<[f64; 2], AppError> {
        let old_reference = fixed_centre_from_big(old_reference)?;
        let new_reference = fixed_centre_from_big(new_reference)?;
        let view = ExactView::new(new_reference, self.camera.exponent, self.camera.orientation);
        let screen = Screen::new(grid_extent[0], grid_extent[1]).map_err(AppError::from)?;
        #[cfg(test)]
        self.note_reference_displacement_calculation();
        reference_displacement(&view, &old_reference, screen).map_err(AppError::from)
    }

    /// Returns the cached finite navigation-centre mirror for allocation-free page facts.
    #[must_use]
    pub const fn navigation_centre_f64(&self) -> [f64; 4] {
        self.navigation_centre_f64
    }

    /// Builds the accepted neutral-height screen map for one refinement extent.
    ///
    /// # Errors
    ///
    /// Returns a typed math refusal for an invalid extent or degenerate accepted view.
    pub fn screen_map(&self, grid_extent: [u32; 2]) -> Result<PoseMap, AppError> {
        let object = self.requested.object_angles;
        let view = self.requested.view;
        let zoom_log2 = self.requested.zoom_log2;
        let key = ScreenMapKey::new(object, view, zoom_log2, grid_extent);
        {
            let mut cached = self.checked_screen_maps.borrow_mut();
            if let Some((index, hit)) =
                cached
                    .iter()
                    .copied()
                    .enumerate()
                    .find_map(|(index, cached)| {
                        cached
                            .filter(|candidate| candidate.key == key)
                            .map(|candidate| (index, candidate))
                    })
            {
                cached[index..].rotate_left(1);
                return Ok(hit.map);
            }
        }
        let map = map_for(object, view, zoom_log2, grid_extent)?;
        let mut cached = self.checked_screen_maps.borrow_mut();
        cached.rotate_left(1);
        cached[2] = Some(CheckedScreenMap { key, map });
        #[cfg(test)]
        self.map_constructions
            .set(self.map_constructions.get().saturating_add(1));
        Ok(map)
    }

    /// Returns the cached rasterized footprint for the current object, view, and extent.
    ///
    /// # Errors
    ///
    /// Returns a typed math refusal for an invalid extent, footprint, or map.
    pub fn scene_footprint(&self, grid_extent: [u32; 2]) -> Result<SceneFootprint, AppError> {
        let object = self.requested.object_angles;
        let view = self.requested.view;
        let key = SceneFootprintKey::new(object, view, grid_extent);
        {
            let mut cached = self.checked_scene_footprints.borrow_mut();
            if let Some((index, hit)) =
                cached
                    .iter()
                    .copied()
                    .enumerate()
                    .find_map(|(index, cached)| {
                        cached
                            .filter(|candidate| candidate.key == key)
                            .map(|candidate| (index, candidate))
                    })
            {
                cached[index..].rotate_left(1);
                return Ok(hit.footprint);
            }
        }
        let footprint =
            scene_footprint(&object, &view, grid_extent[0], grid_extent[1]).map_err(math_error)?;
        let mut cached = self.checked_scene_footprints.borrow_mut();
        cached.rotate_left(1);
        cached[2] = Some(CheckedSceneFootprint { key, footprint });
        #[cfg(test)]
        self.footprint_constructions
            .set(self.footprint_constructions.get().saturating_add(1));
        Ok(footprint)
    }

    /// Builds the coarse backdrop map from the cached main homography at the same extent.
    ///
    /// The cache owns only the neutral-height presented-camera rows. The returned copy carries the
    /// footprint's raster-selected apron, so backdrop use cannot evict an otherwise identical main
    /// map.
    ///
    /// # Errors
    ///
    /// Returns a typed math refusal for an invalid extent, footprint, or map.
    pub fn backdrop_map(&self, grid_extent: [u32; 2]) -> Result<Option<PoseMap>, AppError> {
        let footprint = self.scene_footprint(grid_extent)?;
        if footprint.apron_scale.to_bits() == 1.0_f64.to_bits() {
            return Ok(None);
        }
        match self.screen_map(grid_extent)? {
            PoseMap::Mapped(mut map) => {
                map.apron_scale = footprint.apron_scale;
                Ok(Some(PoseMap::Mapped(map)))
            }
            PoseMap::EdgeOn => Ok(None),
        }
    }

    #[cfg(test)]
    pub(crate) const fn map_construction_count(&self) -> u64 {
        self.map_constructions.get()
    }

    #[cfg(test)]
    pub(crate) const fn footprint_construction_count(&self) -> u64 {
        self.footprint_constructions.get()
    }

    #[cfg(test)]
    pub(crate) const fn main_state_rebuild_count(&self) -> u64 {
        self.main_state_rebuilds
    }

    #[cfg(test)]
    pub(crate) const fn reference_displacement_calculation_count(&self) -> u64 {
        self.reference_displacement_calculations.get()
    }

    fn mapped_screen_map(&self, grid_extent: [u32; 2]) -> Result<Homography, AppError> {
        match self.screen_map(grid_extent)? {
            PoseMap::Mapped(map) => Ok(map),
            PoseMap::EdgeOn => Err(AppError::Math(
                "navigation is undefined for an edge-on plane".to_string(),
            )),
        }
    }
    fn synchronize_shadow(&mut self) -> Result<(), AppError> {
        let state = self.owner.drain_hot();
        if self.owner.epoch_exhausted() {
            return Err(AppError::EpochExhausted);
        }
        self.staged_hot = state.hot;
        self.staged_main = state.main;
        Ok(())
    }

    fn camera_screen(&self) -> Result<Screen, AppError> {
        Screen::new(self.grid_extent[0], self.grid_extent[1]).map_err(AppError::from)
    }

    fn base_plane_pixel(&self, screen_px: [f64; 2]) -> Result<[f64; 2], AppError> {
        self.base_plane_pixel_on(self.camera_screen()?, screen_px)
    }

    fn base_plane_pixel_on(
        &self,
        screen: Screen,
        screen_px: [f64; 2],
    ) -> Result<[f64; 2], AppError> {
        let observer = observer_from_view(&self.camera, &self.requested.view)?;
        Self::intersect(&observer, screen, screen_px)
    }

    fn intersect(
        observer: &Observer<5>,
        screen: Screen,
        screen_px: [f64; 2],
    ) -> Result<[f64; 2], AppError> {
        invert_perspective(observer, screen, screen_px).ok_or_else(|| {
            AppError::Math("the presentation ray does not meet the base plane".to_string())
        })
    }

    fn apply_zoom_quanta(
        &mut self,
        delta_quanta: i32,
        target: Option<&ExactCentre>,
    ) -> Result<f64, AppError> {
        if delta_quanta == 0 {
            return Ok(0.0);
        }
        let mut next = self.camera;
        let screen = self.camera_screen()?;
        if let Some(target) = target {
            zoom_about_point(&mut next, screen, target, delta_quanta).map_err(AppError::from)?;
        } else {
            zoom_about(&mut next, screen, [0.0; 2], delta_quanta).map_err(AppError::from)?;
        }
        self.stage_camera_view(&next)?;
        let zoom_log2 = zoom_log2_from_exponent(next.exponent);
        let applied_delta_log2 = zoom_log2 - self.requested.zoom_log2;
        self.requested.zoom_log2 = zoom_log2;
        self.note_requested_change();
        self.add_reason(OrbitReason::ZOOM_THRESHOLD.union(OrbitReason::CENTRE_THRESHOLD));
        Ok(applied_delta_log2)
    }

    fn navigation_snapshot(
        &self,
        camera: &ExactView,
        reference_centre: &ExactCentre,
        plane: Plane,
    ) -> Result<NavigationSnapshot, AppError> {
        #[cfg(test)]
        self.note_reference_displacement_calculation();
        navigation_snapshot(camera, reference_centre, plane, self.grid_extent)
    }

    #[cfg(test)]
    fn note_reference_displacement_calculation(&self) {
        // Test instrumentation mutates this cell at runtime, so this is not a constant expression.
        self.reference_displacement_calculations.set(
            self.reference_displacement_calculations
                .get()
                .saturating_add(1),
        );
    }

    fn stage_camera_navigation(&mut self) -> Result<u32, AppError> {
        let candidate = self.owner.staged_snapshot();
        self.stage_camera_navigation_with_publication(&candidate)
    }

    fn stage_camera_navigation_with_publication(
        &mut self,
        candidate: &ViewerState,
    ) -> Result<u32, AppError> {
        let camera = self.camera;
        let reference_centre = self.reference_centre;
        self.commit_camera_context(&camera, &reference_centre, self.checked_plane, candidate)
    }

    fn stage_camera_view(&mut self, next: &ExactView) -> Result<u32, AppError> {
        self.stage_camera_view_with_plane(next, self.checked_plane)
    }

    fn stage_camera_view_with_plane(
        &mut self,
        next: &ExactView,
        plane: Plane,
    ) -> Result<u32, AppError> {
        let candidate = self.owner.staged_snapshot();
        self.stage_camera_view_with_publication(next, plane, &candidate)
    }

    fn stage_camera_view_with_publication(
        &mut self,
        next: &ExactView,
        plane: Plane,
        candidate: &ViewerState,
    ) -> Result<u32, AppError> {
        let reference_centre = self.reference_centre;
        self.commit_camera_context(next, &reference_centre, plane, candidate)
    }

    fn replace_camera_context(
        &mut self,
        next: &ExactView,
        reference_centre: &ExactCentre,
        plane: Plane,
    ) -> Result<u32, AppError> {
        let candidate = self.owner.staged_snapshot();
        self.replace_camera_context_with_publication(next, reference_centre, plane, &candidate)
    }

    fn replace_camera_context_with_publication(
        &mut self,
        next: &ExactView,
        reference_centre: &ExactCentre,
        plane: Plane,
        candidate: &ViewerState,
    ) -> Result<u32, AppError> {
        self.commit_camera_context(next, reference_centre, plane, candidate)
    }

    fn commit_camera_context(
        &mut self,
        next: &ExactView,
        reference_centre: &ExactCentre,
        plane: Plane,
        candidate: &ViewerState,
    ) -> Result<u32, AppError> {
        let snapshot = self.navigation_snapshot(next, reference_centre, plane)?;
        let centre_f64 = snapshot.centre_f64;
        let generation = self
            .owner
            .replace_and_stage_navigation_snapshot(snapshot, &candidate.hot, &candidate.main)
            .map_err(owner_error)?;
        let staged = self.owner.staged_snapshot();
        self.camera = *next;
        self.reference_centre = *reference_centre;
        self.checked_plane = plane;
        self.navigation_centre_f64 = centre_f64;
        self.staged_hot = staged.hot;
        self.staged_main = staged.main;
        Ok(generation)
    }

    fn add_reason(&mut self, reason: OrbitReason) {
        self.pending_reason = Some(
            self.pending_reason
                .map_or(reason, |pending| pending.union(reason)),
        );
    }

    const fn note_requested_change(&mut self) {
        self.requested_revision = self.requested_revision.saturating_add(1);
    }
}

fn navigation_snapshot(
    camera: &ExactView,
    reference_centre: &ExactCentre,
    plane: Plane,
    grid_extent: [u32; 2],
) -> Result<NavigationSnapshot, AppError> {
    let screen = Screen::new(grid_extent[0], grid_extent[1]).map_err(AppError::from)?;
    Ok(NavigationSnapshot {
        centre: big_centre_from_fixed(&camera.centre)?,
        reference_centre: big_centre_from_fixed(reference_centre)?,
        plane,
        grid_width: grid_extent[0],
        zoom_log2: zoom_log2_from_exponent(camera.exponent),
        centre_from_reference_px: reference_displacement(camera, reference_centre, screen)
            .map_err(AppError::from)?,
        centre_f64: centre_to_f64(&camera.centre)?,
    })
}

fn orientation_delta(
    current: &Orientation<4>,
    target: &Orientation<4>,
) -> Result<Orientation<4>, AppError> {
    let mut deltas = [[Turn::ZERO; 4]; 4];
    for (first, (output, (current_row, target_row))) in deltas
        .iter_mut()
        .zip(current.angles().iter().zip(target.angles()))
        .enumerate()
    {
        for (delta, (current, target)) in output
            .iter_mut()
            .zip(current_row.iter().zip(target_row))
            .skip(first + 1)
        {
            *delta = current.inverse().wrapping_add(*target);
        }
    }
    Orientation::new(deltas).map_err(AppError::from)
}

fn f64_bits_eq<const N: usize>(first: [f64; N], second: [f64; N]) -> bool {
    first
        .into_iter()
        .zip(second)
        .all(|(first, second)| first.to_bits() == second.to_bits())
}

fn map_for(
    object: ObjectAngles,
    view: ViewControls,
    zoom_log2: f64,
    grid_extent: [u32; 2],
) -> Result<PoseMap, AppError> {
    let [width, height] = grid_extent;
    let aspect = f64::from(width) / f64::from(height);
    match screen_to_plane(&object, &view, zoom_log2, width, height, aspect) {
        Ok(map) => Ok(PoseMap::Mapped(map)),
        Err(MathError::DegenerateViewMap) => Ok(PoseMap::EdgeOn),
        Err(error) => Err(math_error(error)),
    }
}
fn axis(value: u32) -> Result<Axis4, AppError> {
    match value {
        0 => Ok(Axis4::E1),
        1 => Ok(Axis4::E2),
        2 => Ok(Axis4::E3),
        3 => Ok(Axis4::E4),
        _ => Err(AppError::Worker(format!(
            "plane seed axis {value} is outside 0..3"
        ))),
    }
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "Result::map_err supplies the owned sibling error"
)]
fn math_error(error: ember_julibrot_math::MathError) -> AppError {
    AppError::Math(error.to_string())
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "Result::map_err supplies the owned sibling error"
)]
fn owner_error(error: ember_julibrot_worker::OwnerError) -> AppError {
    AppError::Worker(error.to_string())
}

#[cfg(test)]
mod tests {
    use std::{
        fmt::Write as _,
        time::{Duration, Instant},
    };

    use ember_julibrot_math::{
        ObjectAngles, PICTURE_FAST_EDIT_BUDGET, PlaneAngles, PoseMap, PrecisionMode, ViewControls,
    };
    use ember_julibrot_present::PaletteId;
    use ember_julibrot_worker::{
        EncodedCentre, HotState, MainState, ORBIT_BUDGET_US_PER_SECOND, OrbitDisposition,
        OrbitHandle, OrbitReason, OrbitRegistry, OrbitRequest, ReferenceOrbitRecord, SubmitOutcome,
        ViewerState, WorkerChannel, WorkerConfig, WorkerMode,
    };

    use crate::AppError;

    use super::{
        BOX_CLICK_THRESHOLD_PX, ExactCentre, ExactView, INITIAL_ITERATION_CAP,
        NAVIGATION_PRECISION_BITS, NavigationEdit, PRESET_ROWS, SCALE_RANGE_LOG2,
        SEAHORSE_VALLEY_TARGET, ViewerController, anchor_px_up, box_zoom_delta_log2,
        css_from_anchor_px_up, drag_delta_px_down, is_box_selection, preset_row,
    };

    fn drag_fixture(yaw: f64) -> ViewerController {
        let mut viewer = ViewerController::new(REFERENCE_GRID).expect("canonical viewer");
        viewer
            .set_view_controls(ViewControls {
                camera_yaw: yaw,
                ..ViewControls::MANDELBROT_FLAT
            })
            .expect("yaw");
        viewer.set_crosshair([160.0, 0.0]).expect("grab");
        viewer
    }

    #[test]
    fn centre_based_drag_depends_on_event_subdivision_under_yaw() {
        let yaw = 3.0_f64.atan2(4.0);
        let drag = |angle, steps: &[f64]| {
            let mut viewer = drag_fixture(angle);
            for &step in steps {
                viewer.pan_px([step, 0.0]).expect("delta pan");
            }
            viewer.crosshair_plane_px().expect("project grabbed point")[0]
        };
        // At this yaw u = 0.8 x / (1 + x/3200). Inverting each delta at
        // zero subtracts 640/3 or 6400/31 local pixels instead of 5120/21.
        let forward = |x: f64| 0.8 * x / (1.0 + x / 3200.0);
        for steps in [&[160.0][..], &[80.0, 80.0][..]] {
            assert!((drag(0.0, steps) - 320.0).abs() < 1.0e-6);
        }
        let one = drag(yaw, &[160.0]);
        let two = drag(yaw, &[80.0, 80.0]);
        assert!(
            (one - forward(640.0 / 3.0 + 640.0 / 3.0)).abs() < 1.0e-6,
            "{one}"
        );
        assert!(
            (two - forward(640.0 / 3.0 + 6400.0 / 31.0)).abs() < 1.0e-6,
            "{two}"
        );
    }

    #[test]
    fn endpoint_drag_reaches_the_grabbed_point_and_composes_exactly() {
        let yaw = 3.0_f64.atan2(4.0);
        let mut expected = None;
        for path in [
            &[160.0, 320.0][..],
            &[160.0, 240.0, 320.0],
            &[160.0, 165.25, 249.75, 252.5, 320.0],
        ] {
            let mut viewer = drag_fixture(yaw);
            let start = viewer.camera.centre;
            let target = viewer.crosshair;
            let mut offset = 0.0;
            for step in path.windows(2) {
                let NavigationEdit::Pan { centre_delta_px } =
                    viewer.pan_between([step[0], 0.0], [step[1], 0.0]).unwrap()
                else {
                    panic!("missing pan")
                };
                offset -= centre_delta_px[0];
            }
            let local = 640.0 / 3.0 + offset;
            assert!((0.8 * local / (1.0 + local / 3200.0) - 320.0).abs() < 1.0e-6);
            let [x, y] = viewer.crosshair_plane_px().unwrap();
            assert!((x - 320.0).abs() < 1.0e-6 && y.abs() < 1.0e-6, "{x} {y}");
            assert_eq!(viewer.crosshair, target);
            assert_eq!(
                *expected.get_or_insert(viewer.camera.centre),
                viewer.camera.centre
            );
            for step in path.windows(2).rev() {
                viewer.pan_between([step[1], 0.0], [step[0], 0.0]).unwrap();
            }
            assert_eq!(start, viewer.camera.centre);
        }
    }

    #[test]
    fn failed_drag_endpoint_does_not_publish_a_partial_edit() {
        let mut viewer = drag_fixture(0.0);
        // With pitch -atan(10), the horizon is 960 / 4 * 8 / 10 = 192 pixels
        // above the centre. Both sides of it are inside the 540-pixel canvas.
        viewer
            .set_view_controls(ViewControls {
                camera_pitch: -10.0_f64.atan(),
                ..ViewControls::MANDELBROT_FLAT
            })
            .expect("pitched view");
        let below = [0.0, 160.0];
        let above = [0.0, 224.0];
        viewer.base_plane_pixel(below).expect("visible floor");
        let before = navigation_transaction_state(&viewer);
        for (from, to) in [
            (below, above),
            (above, below),
            ([f64::NAN, 0.0], below),
            (below, [f64::INFINITY, 0.0]),
        ] {
            assert_eq!(
                viewer.pan_between(from, to).unwrap_err(),
                AppError::Math("the presentation ray does not meet the base plane".to_string())
            );
            assert_eq!(navigation_transaction_state(&viewer), before);
        }
    }

    /// The reference browser geometry: a 960x540 render grid laid out at this client rectangle.
    const REFERENCE_RECT: [f64; 2] = [1_022.793_762_207_031_2, 575.315_673_828_125];
    const REFERENCE_GRID: [u32; 2] = [960, 540];
    /// Covers the downstream presentation boundary while remaining imperceptible.
    const ROUND_TRIP_ANCHOR_TOLERANCE_PX: f64 = 1.0e-3;
    const ROUND_TRIP_SAMPLE_INDEX: u32 = 405 * REFERENCE_GRID[0] + 720;
    /// The best of five full-width edits must stay inside the audited 0.392 ms/edit envelope.
    const MAXIMUM_VIEW_EDIT_WALL: Duration = Duration::from_micros(392);

    #[derive(Debug, Eq, PartialEq)]
    struct HotBits([u64; 5]);

    #[derive(Debug, Eq, PartialEq)]
    struct MainBits {
        words: [u32; 11],
        centre: [u64; 4],
        origin: [u64; 4],
        reference_shift: [u64; 2],
    }

    #[derive(Debug, Eq, PartialEq)]
    struct ViewerBits {
        epoch: u64,
        hot: HotBits,
        main: MainBits,
    }

    #[derive(Debug, Eq, PartialEq)]
    struct RequestedBits {
        plane_origin: [u64; 4],
        zoom_log2: u64,
        object: [u64; 6],
        iteration_cap: u32,
        precision_mode: u32,
        palette: u32,
        view: [u64; 20],
    }

    #[derive(Debug, PartialEq)]
    struct NavigationTransactionState {
        camera: ExactView,
        reference_centre: ExactCentre,
        owner_published: ViewerBits,
        owner_staged: ViewerBits,
        owner_centre: Option<ember_julibrot_math::BigCentre>,
        owner_reference: Option<ember_julibrot_math::BigCentre>,
        owner_plane: Option<[u32; 8]>,
        owner_grid_width: Option<u32>,
        owner_pending_depth: u32,
        owner_generation: u32,
        requested: RequestedBits,
        requested_revision: u64,
        crosshair: Option<ExactCentre>,
        app_hot: HotBits,
        app_main: MainBits,
        checked_plane: [u32; 8],
        navigation_centre_f64: [u64; 4],
        pending_reason: Option<OrbitReason>,
        pending_reference_centre: Option<(u32, ember_julibrot_math::BigCentre)>,
    }

    const fn hot_bits(hot: HotState) -> HotBits {
        HotBits([
            hot.zoom_log2.to_bits(),
            hot.plane_theta_1.to_bits(),
            hot.plane_theta_2.to_bits(),
            hot.centre_from_reference_px[0].to_bits(),
            hot.centre_from_reference_px[1].to_bits(),
        ])
    }

    const fn main_bits(main: MainState) -> MainBits {
        MainBits {
            words: [
                main.generation_applied,
                main.centre_revision,
                main.requested_iter_cap,
                main.delivered_iter_cap,
                main.precision_bits,
                main.orbit_length,
                main.palette_id,
                main.orbit_id,
                main.plane_axis_a,
                main.plane_axis_b,
                main.precision_mode,
            ],
            centre: [
                main.centre_f64[0].to_bits(),
                main.centre_f64[1].to_bits(),
                main.centre_f64[2].to_bits(),
                main.centre_f64[3].to_bits(),
            ],
            origin: [
                main.plane_origin_f64[0].to_bits(),
                main.plane_origin_f64[1].to_bits(),
                main.plane_origin_f64[2].to_bits(),
                main.plane_origin_f64[3].to_bits(),
            ],
            reference_shift: [
                main.reference_shift_px[0].to_bits(),
                main.reference_shift_px[1].to_bits(),
            ],
        }
    }

    const fn viewer_bits(state: ViewerState) -> ViewerBits {
        ViewerBits {
            epoch: state.epoch,
            hot: hot_bits(state.hot),
            main: main_bits(state.main),
        }
    }

    const fn plane_bits(plane: ember_julibrot_math::Plane) -> [u32; 8] {
        [
            plane.basis_u[0].to_bits(),
            plane.basis_u[1].to_bits(),
            plane.basis_u[2].to_bits(),
            plane.basis_u[3].to_bits(),
            plane.basis_v[0].to_bits(),
            plane.basis_v[1].to_bits(),
            plane.basis_v[2].to_bits(),
            plane.basis_v[3].to_bits(),
        ]
    }

    fn requested_bits(requested: &super::RequestedControls) -> RequestedBits {
        RequestedBits {
            plane_origin: requested.plane_origin.map(f64::to_bits),
            zoom_log2: requested.zoom_log2.to_bits(),
            object: requested.object_angles.as_array().map(f64::to_bits),
            iteration_cap: requested.iteration_cap,
            precision_mode: requested.precision_mode as u32,
            palette: requested.palette as u32,
            view: requested.view.as_array().map(f64::to_bits),
        }
    }

    fn navigation_transaction_state(viewer: &ViewerController) -> NavigationTransactionState {
        NavigationTransactionState {
            camera: viewer.camera,
            reference_centre: viewer.reference_centre,
            owner_published: viewer_bits(viewer.owner.snapshot()),
            owner_staged: viewer_bits(viewer.owner.staged_snapshot()),
            owner_centre: viewer.owner.navigation_centre(),
            owner_reference: viewer.owner.reference_centre(),
            owner_plane: viewer.owner.navigation_plane().map(plane_bits),
            owner_grid_width: viewer.owner.navigation_grid_width(),
            owner_pending_depth: viewer.owner.navigation_pending_depth(),
            owner_generation: viewer.owner.latest_requested_generation(),
            requested: requested_bits(&viewer.requested),
            requested_revision: viewer.requested_revision,
            crosshair: viewer.crosshair,
            app_hot: hot_bits(viewer.staged_hot),
            app_main: main_bits(viewer.staged_main),
            checked_plane: plane_bits(viewer.checked_plane),
            navigation_centre_f64: viewer.navigation_centre_f64.map(f64::to_bits),
            pending_reason: viewer.pending_reason,
            pending_reference_centre: viewer.pending_reference_centre.clone(),
        }
    }

    fn apply_anchored_zoom(
        viewer: &mut ViewerController,
        delta_log2: f64,
        anchor_px_up: [f64; 2],
    ) -> NavigationEdit {
        let retained_crosshair = viewer.crosshair;
        viewer
            .set_crosshair(anchor_px_up)
            .expect("finite zoom anchor");
        let edit = viewer
            .zoom_about_crosshair(delta_log2)
            .expect("finite anchored zoom");
        // The retired direct wheel entry used a transient pointer anchor, not a new saved target.
        viewer.crosshair = retained_crosshair;
        edit
    }

    fn set_close_measured_row(viewer: &mut ViewerController) {
        viewer
            .set_object_angles(ObjectAngles {
                rho_13: -1.316_653_720_171_549_4,
                rho_24: -1.316_653_720_171_549_4,
                ..ObjectAngles::IDENTITY
            })
            .expect("measured object angles");
        let mut camera = [0.0; 10];
        camera[1] = -0.254_142_606_623_347_1;
        camera[4] = -0.254_142_606_623_347_1;
        viewer
            .set_view_controls(ViewControls {
                height_scale: 4.0,
                distance_five: 2.0,
                distance_four: 2.0,
                camera_yaw: 0.960_422_302_787_256,
                camera_pitch: core::f64::consts::PI,
                camera,
                camera_translation: [0.0; 5],
            })
            .expect("measured relief view");
    }

    fn object_angles_from_array(values: [f64; 6]) -> ObjectAngles {
        let [rho_12, rho_13, rho_14, rho_23, rho_24, rho_34] = values;
        ObjectAngles {
            rho_12,
            rho_13,
            rho_14,
            rho_23,
            rho_24,
            rho_34,
        }
    }

    fn view_controls_from_array(values: [f64; 20]) -> ViewControls {
        let [
            c12,
            c13,
            c14,
            c23,
            c24,
            c34,
            c15,
            c25,
            c35,
            c45,
            t1,
            t2,
            t3,
            t4,
            t5,
            camera_yaw,
            camera_pitch,
            height_scale,
            distance_five,
            distance_four,
        ] = values;
        ViewControls {
            camera: [c12, c13, c14, c23, c24, c34, c15, c25, c35, c45],
            camera_translation: [t1, t2, t3, t4, t5],
            camera_yaw,
            camera_pitch,
            height_scale,
            distance_five,
            distance_four,
        }
    }

    /// The screen-to-slice conversion and the slice-to-screen one are each other's inverse.
    ///
    /// The crosshair is drawn from the projection and the point is stored from the conversion, so
    /// a discrepancy between the two would be a marker that sits beside the feature it names — the
    /// exact complaint this pair of functions exists to answer.
    #[test]
    fn the_pointer_conversion_and_its_projection_round_trip() {
        for point in [
            [0.0, 0.0],
            [REFERENCE_RECT[0] / 2.0, REFERENCE_RECT[1] / 2.0],
            [REFERENCE_RECT[0], REFERENCE_RECT[1]],
            [17.5, 431.25],
            [1_002.5, 3.75],
        ] {
            let anchor =
                anchor_px_up(point, REFERENCE_RECT, REFERENCE_GRID).expect("a finite anchor");
            let back = css_from_anchor_px_up(anchor, REFERENCE_RECT, REFERENCE_GRID)
                .expect("a finite projection");
            assert!((back[0] - point[0]).abs() < 1.0e-9, "x round trip");
            assert!((back[1] - point[1]).abs() < 1.0e-9, "y round trip");
        }
        // The centre of the client rectangle is the origin of the slice offset, and the y axis is
        // flipped exactly once on the way through.
        let centre = anchor_px_up(
            [REFERENCE_RECT[0] / 2.0, REFERENCE_RECT[1] / 2.0],
            REFERENCE_RECT,
            REFERENCE_GRID,
        )
        .expect("a finite anchor");
        assert!(centre[0].abs() < 1.0e-12 && centre[1].abs() < 1.0e-12);
        let above = anchor_px_up(
            [REFERENCE_RECT[0] / 2.0, REFERENCE_RECT[1] / 2.0 - 10.0],
            REFERENCE_RECT,
            REFERENCE_GRID,
        )
        .expect("a finite anchor");
        assert!(above[1] > 0.0, "a pointer above the centre is +y up");
        assert!(css_from_anchor_px_up([f64::NAN, 0.0], REFERENCE_RECT, REFERENCE_GRID).is_err());
        assert!(css_from_anchor_px_up([0.0, 0.0], [0.0, 1.0], REFERENCE_GRID).is_err());
    }

    /// A click stores a point on the slice and moves nothing.
    #[test]
    fn a_click_stores_a_point_and_leaves_the_picture_where_it_was() {
        let mut viewer = ViewerController::new(960).expect("canonical viewer");
        let before_zoom = viewer.requested().zoom_log2;
        let before_centre = viewer
            .navigation_centre()
            .expect("configured navigation")
            .to_f64_mirror();
        assert_eq!(
            viewer
                .crosshair_centre_f64()
                .map(|point| point.map(f64::to_bits)),
            Some(SEAHORSE_VALLEY_TARGET.map(f64::to_bits))
        );
        assert!(viewer.crosshair_plane_px().is_some());
        viewer.set_crosshair([120.0, -45.0]).expect("finite click");
        let after_centre = viewer
            .navigation_centre()
            .expect("configured navigation")
            .to_f64_mirror();
        assert!((viewer.requested().zoom_log2 - before_zoom).abs() < f64::EPSILON);
        assert_eq!(
            before_centre, after_centre,
            "a click is not a navigation edit"
        );
        let drawn = viewer
            .crosshair_plane_px()
            .expect("a stored point projects");
        assert!((drawn[0] - 120.0).abs() < 1.0e-6);
        assert!((drawn[1] + 45.0).abs() < 1.0e-6);
        assert!(viewer.crosshair_precision_bits().is_some());
        assert_ne!(
            viewer
                .crosshair_centre_f64()
                .map(|point| point.map(f64::to_bits)),
            Some(SEAHORSE_VALLEY_TARGET.map(f64::to_bits))
        );
        viewer.clear_crosshair();
        assert_eq!(viewer.crosshair_plane_px(), None);
    }

    /// Zooming about the crosshair leaves the point under it, which is the accuracy oracle.
    #[test]
    fn a_zoom_about_the_crosshair_leaves_the_point_under_it() {
        let mut viewer = ViewerController::new(960).expect("canonical viewer");
        viewer.set_crosshair([200.0, 130.0]).expect("finite click");
        for step in [3.0, 7.5, -2.25] {
            viewer.zoom_about_crosshair(step).expect("finite zoom");
            let drawn = viewer
                .crosshair_plane_px()
                .expect("a stored point projects");
            assert!(
                (drawn[0] - 200.0).abs() < 1.0e-6 && (drawn[1] - 130.0).abs() < 1.0e-6,
                "the crosshair moved to {drawn:?} after a zoom of {step}"
            );
        }
        // With no point stored the anchor is the screen centre, which is the old behaviour.
        let mut plain = ViewerController::new(960).expect("canonical viewer");
        plain.clear_crosshair();
        let before = plain
            .navigation_centre()
            .expect("configured navigation")
            .to_f64_mirror();
        plain.zoom_about_crosshair(4.0).expect("finite zoom");
        let after = plain
            .navigation_centre()
            .expect("configured navigation")
            .to_f64_mirror();
        assert_eq!(before, after, "a centred zoom does not move the centre");
    }

    struct RoundTripReferenceAcceptance {
        accepted: ViewerState,
        before_hot: HotState,
        disposition: OrbitDisposition,
        expected_displacement: [f64; 2],
        expected_revision: u32,
        generation: u32,
        generation_before: u32,
        handle: OrbitHandle,
        registry_retained_handle: bool,
        response_length: u32,
        response_precision_bits: u32,
        response_revision: u32,
        shift: [f64; 2],
    }

    struct RoundTripReferenceRequest {
        before_hot: HotState,
        expected_displacement: [f64; 2],
        generation_before: u32,
        plane: ember_julibrot_math::Plane,
        sampled: super::ReferenceSubmission,
        shift: [f64; 2],
    }

    fn prepare_round_trip_sampled_reference(
        viewer: &mut ViewerController,
    ) -> RoundTripReferenceRequest {
        while let Some(pending) = viewer.take_reference_submission() {
            assert!(viewer.finish_reference_submission(pending.navigation.generation));
        }
        let generation = viewer
            .request_reference_for_pixel(ROUND_TRIP_SAMPLE_INDEX, REFERENCE_GRID)
            .expect("off-centre round-trip reference request");
        let sampled = viewer
            .take_reference_submission()
            .expect("sampled round-trip reference submission");
        assert_eq!(sampled.navigation.generation, generation);
        let plane = viewer
            .navigation_plane()
            .expect("round-trip navigation plane");
        let old_reference = viewer.reference_centre().expect("round-trip old reference");
        let before_hot = viewer.published_hot();
        let shift = viewer
            .reference_shift_px(&old_reference, &sampled.reference_centre, REFERENCE_GRID)
            .expect("sampled round-trip shift projects");
        let sampled_reference = super::fixed_centre_from_big(&sampled.reference_centre)
            .expect("sampled reference is the camera width");
        let expected_displacement = ember_camera::reference_displacement(
            &viewer.camera,
            &sampled_reference,
            viewer.camera_screen().expect("round-trip screen"),
        )
        .expect("sampled round-trip displacement projects");
        RoundTripReferenceRequest {
            before_hot,
            expected_displacement,
            generation_before: viewer.published_main().generation_applied,
            plane,
            sampled,
            shift,
        }
    }

    fn request_round_trip_sampled_reference(
        viewer: &mut ViewerController,
    ) -> RoundTripReferenceAcceptance {
        let RoundTripReferenceRequest {
            before_hot,
            expected_displacement,
            generation_before,
            plane,
            sampled,
            shift,
        } = prepare_round_trip_sampled_reference(viewer);
        let generation = sampled.navigation.generation;
        let expected_revision = sampled.navigation.centre_revision;
        let centre = EncodedCentre::encode_math(&sampled.reference_centre, expected_revision)
            .expect("sampled round-trip centre encodes");
        let request = OrbitRequest::new(
            generation,
            centre,
            1,
            sampled.reference_centre.precision_bits,
            INITIAL_ITERATION_CAP,
            PrecisionMode::PictureFast,
            sampled.reason,
        )
        .expect("sampled round-trip request");
        let (endpoint, producer) = WorkerChannel::new(
            WorkerConfig {
                max_iter: INITIAL_ITERATION_CAP,
            },
            WorkerMode::SameThread,
        )
        .expect("sampled round-trip channel");
        assert_eq!(endpoint.submit(request), SubmitOutcome::Transferred);
        let mut registry = OrbitRegistry::new();
        let handle = registry
            .insert(generation, ())
            .expect("sampled round-trip handle");
        let lease = producer
            .next_request()
            .expect("sampled round-trip request decodes")
            .expect("sampled round-trip producer receives the request");
        producer
            .complete(
                lease,
                &[ReferenceOrbitRecord { re: 0.0, im: 0.0 }],
                sampled.reference_centre.precision_bits,
                1,
                ORBIT_BUDGET_US_PER_SECOND,
            )
            .expect("sampled round-trip orbit completes");
        let mut response = endpoint
            .next_arrival()
            .expect("sampled round-trip orbit arrives");
        let response_revision = response.centre_revision();
        let response_length = response.length();
        let response_precision_bits = response.precision_bits();
        let configured = viewer.configure_navigation_context(
            &sampled.navigation.centre,
            &sampled.reference_centre,
            plane,
        );
        let disposition = if configured.is_ok() {
            viewer.accept_reference_orbit(&response, handle, shift)
        } else {
            OrbitDisposition::Stale
        };
        let credited = endpoint.return_credit(&mut response, disposition, 0);
        credited.expect("sampled round-trip orbit credit returns");
        configured.expect("sampled round-trip navigation context");
        let accepted = viewer.drain_main().expect("sampled round-trip MAIN");
        let registry_retained_handle = registry.get(handle).is_ok();
        RoundTripReferenceAcceptance {
            accepted,
            before_hot,
            disposition,
            expected_displacement,
            expected_revision,
            generation,
            generation_before,
            handle,
            registry_retained_handle,
            response_length,
            response_precision_bits,
            response_revision,
            shift,
        }
    }

    fn assert_round_trip_sampled_reference(acceptance: &RoundTripReferenceAcceptance) {
        assert_eq!(acceptance.disposition, OrbitDisposition::Applied);
        assert_ne!(acceptance.shift.map(f64::to_bits), [0_u64; 2]);
        let configured_hot = acceptance.accepted.hot;
        assert_ne!(
            acceptance
                .before_hot
                .centre_from_reference_px
                .map(f64::to_bits),
            configured_hot.centre_from_reference_px.map(f64::to_bits),
            "the sampled reference replaces the prior coordinate frame"
        );
        for (configured_component, expected_component) in configured_hot
            .centre_from_reference_px
            .into_iter()
            .zip(acceptance.expected_displacement)
        {
            assert!(
                (configured_component - expected_component).abs() <= ROUND_TRIP_ANCHOR_TOLERANCE_PX,
                "sampled reference coordinate frame does not match its expected displacement"
            );
        }
        assert!(acceptance.accepted.main.generation_applied > acceptance.generation_before);
        assert_eq!(
            acceptance.accepted.main.generation_applied,
            acceptance.generation
        );
        assert_eq!(
            acceptance.accepted.main.centre_revision,
            acceptance.expected_revision
        );
        assert_eq!(
            acceptance.accepted.main.centre_revision,
            acceptance.response_revision
        );
        assert_eq!(acceptance.accepted.main.orbit_id, acceptance.handle.id);
        assert_eq!(
            acceptance.accepted.main.orbit_length,
            acceptance.response_length
        );
        assert_eq!(
            acceptance.accepted.main.precision_bits,
            acceptance.response_precision_bits
        );
        assert_eq!(
            acceptance
                .accepted
                .main
                .reference_shift_px
                .map(f64::to_bits),
            acceptance.shift.map(f64::to_bits)
        );
        assert!(acceptance.registry_retained_handle);
    }

    fn accept_round_trip_sampled_reference(viewer: &mut ViewerController) {
        let acceptance = request_round_trip_sampled_reference(viewer);
        assert_round_trip_sampled_reference(&acceptance);
    }

    fn deep_zoom_rotation_round_trip_residual(zoom_log2: f64) -> f64 {
        let mut viewer = ViewerController::new(REFERENCE_GRID).expect("canonical viewer");
        let anchor = [240.0, 135.0];
        viewer.set_crosshair(anchor).expect("off-centre target");
        viewer.set_zoom_log2(zoom_log2).expect("first deep zoom");
        let started = viewer
            .crosshair_plane_px()
            .expect("the first deep target projects");

        let original = viewer.requested().object_angles;
        let mut rotated = original;
        rotated.rho_34 += 0.3;
        viewer.set_object_angles(rotated).expect("in-plane turn");
        viewer
            .set_zoom_log2(SCALE_RANGE_LOG2[0])
            .expect("extreme zoom out");
        viewer.set_object_angles(original).expect("inverse turn");
        viewer.set_zoom_log2(zoom_log2).expect("second deep zoom");
        accept_round_trip_sampled_reference(&mut viewer);

        let returned = viewer
            .crosshair_plane_px()
            .expect("the returned deep target projects");
        (started[0] - returned[0]).hypot(started[1] - returned[1])
    }

    fn report_round_trip(zoom_log2: f64, residual_px: f64, limit_px: f64) {
        let mut report = String::new();
        let _written = writeln!(
            report,
            "ROUND_TRIP zoom_log2={zoom_log2:.1} residual_px={residual_px:.9} limit_px={limit_px:.3}"
        );
        std::io::Write::write_all(&mut std::io::stdout().lock(), report.as_bytes())
            .expect("round-trip measurements write to test output");
    }

    #[test]
    fn zoom_fourteen_rotation_round_trip_is_sub_pixel() {
        let residual = deep_zoom_rotation_round_trip_residual(14.0);
        report_round_trip(14.0, residual, ROUND_TRIP_ANCHOR_TOLERANCE_PX);
        assert!(
            residual <= ROUND_TRIP_ANCHOR_TOLERANCE_PX,
            "zoom 14 returned {residual:.9} px from its deep anchor"
        );
    }

    /// The exact record returns the zoom-54 target within its one-readout projection budget.
    ///
    /// The former bignum edit path returned 1,224.859904134 pixels away. Every edit in this trip
    /// now changes integer camera fields, and the only remaining comparison is the crate's final
    /// binary64 projection boundary.
    #[test]
    fn zoom_fifty_four_rotation_round_trip_meets_the_camera_bound() {
        let residual = deep_zoom_rotation_round_trip_residual(54.0);
        report_round_trip(54.0, residual, ember_camera::PROJECT_PIXEL_TOLERANCE_PIXELS);
        assert!(
            residual <= ember_camera::PROJECT_PIXEL_TOLERANCE_PIXELS,
            "zoom 54 returned {residual:.9} px, above the exact camera projection bound"
        );
    }

    #[test]
    fn highest_precision_view_edit_reports_its_wall_time() {
        let mut viewer = ViewerController::new(REFERENCE_GRID).expect("canonical viewer");
        viewer
            .set_zoom_log2(SCALE_RANGE_LOG2[1])
            .expect("highest supported precision");
        let displacement_count_before = viewer.reference_displacement_calculation_count();
        let mut samples = [Duration::ZERO; 5];
        for measurement in &mut samples {
            let started = Instant::now();
            viewer.pan_px([1.0, -1.0]).expect("full-precision pan");
            *measurement = started.elapsed();
        }
        let walls_us = samples.map(|duration| duration.as_micros());
        let best = samples
            .into_iter()
            .min()
            .expect("five timing samples have a minimum");
        let displacement_count = viewer
            .reference_displacement_calculation_count()
            .saturating_sub(displacement_count_before);
        assert_eq!(displacement_count, 5);
        let mut report = String::new();
        let _written = writeln!(
            report,
            "TIMING highest-precision-view-edit zoom_log2={:.1} wall_us={walls_us:?} best_us={} displacement_calls={displacement_count} release_bound_us={}",
            SCALE_RANGE_LOG2[1],
            best.as_micros(),
            MAXIMUM_VIEW_EDIT_WALL.as_micros()
        );
        std::io::Write::write_all(&mut std::io::stdout().lock(), report.as_bytes())
            .expect("view-edit timing writes to test output");
        #[cfg(not(debug_assertions))]
        assert!(
            best < MAXIMUM_VIEW_EDIT_WALL,
            "best highest-precision edit took {best:?}, above {MAXIMUM_VIEW_EDIT_WALL:?}"
        );

        viewer
            .set_crosshair([173.0, -91.0])
            .expect("non-origin exact target");
        assert_ne!(viewer.crosshair, Some(viewer.camera.centre));
        let quantum = 1.0 / f64::from(ember_camera::EXPONENT_QUANTA_PER_OCTAVE);
        let displacement_count_before = viewer.reference_displacement_calculation_count();
        let mut target_samples = [Duration::ZERO; 5];
        for (index, measurement) in target_samples.iter_mut().enumerate() {
            let started = Instant::now();
            if index % 2 == 0 {
                viewer
                    .zoom_about_crosshair(-quantum)
                    .expect("one exact target quantum down");
            } else {
                viewer
                    .set_zoom_log2(SCALE_RANGE_LOG2[1])
                    .expect("one exact target quantum up");
            }
            *measurement = started.elapsed();
        }
        let target_walls_us = target_samples.map(|duration| duration.as_micros());
        let target_best = target_samples
            .into_iter()
            .min()
            .expect("five target timing samples have a minimum");
        let target_displacement_count = viewer
            .reference_displacement_calculation_count()
            .saturating_sub(displacement_count_before);
        assert_eq!(target_displacement_count, 5);
        let mut target_report = String::new();
        let _written = writeln!(
            target_report,
            "TIMING highest-precision-target-zoom zoom_log2={:.1} wall_us={target_walls_us:?} best_us={} displacement_calls={target_displacement_count} release_bound_us={}",
            SCALE_RANGE_LOG2[1],
            target_best.as_micros(),
            MAXIMUM_VIEW_EDIT_WALL.as_micros()
        );
        std::io::Write::write_all(&mut std::io::stdout().lock(), target_report.as_bytes())
            .expect("target-zoom timing writes to test output");
        #[cfg(not(debug_assertions))]
        assert!(
            target_best < MAXIMUM_VIEW_EDIT_WALL,
            "best highest-precision target zoom took {target_best:?}, above {MAXIMUM_VIEW_EDIT_WALL:?}"
        );
    }

    #[test]
    fn steady_frames_do_not_recompute_reference_displacement() {
        let mut viewer = ViewerController::new(REFERENCE_GRID).expect("canonical viewer");
        let before = viewer.reference_displacement_calculation_count();
        for _ in 0..8 {
            viewer.drain_hot(REFERENCE_GRID).expect("steady frame");
        }
        assert_eq!(viewer.reference_displacement_calculation_count(), before);
        viewer.pan_px([1.0, -1.0]).expect("one exact edit");
        assert_eq!(
            viewer.reference_displacement_calculation_count(),
            before + 1
        );
    }

    #[test]
    fn generation_refusal_leaves_the_complete_camera_publication_transaction_unchanged() {
        let mut viewer = ViewerController::new(REFERENCE_GRID).expect("canonical viewer");
        viewer.owner.note_requested_generation(u32::MAX);
        let before = navigation_transaction_state(&viewer);
        let error = viewer
            .set_object_angles(ObjectAngles {
                rho_13: 0.125,
                ..ObjectAngles::IDENTITY
            })
            .expect_err("the exhausted generation refuses an object turn");
        assert_eq!(
            error,
            AppError::Worker("owner generation is exhausted".to_string())
        );
        assert_eq!(navigation_transaction_state(&viewer), before);
    }

    #[test]
    fn centre_revision_refusal_leaves_the_complete_saved_view_transaction_unchanged() {
        let mut viewer = ViewerController::new(REFERENCE_GRID).expect("canonical viewer");
        let mut saved = crate::saved::capture_saved_view(&viewer).expect("canonical row");
        saved.object[1] = 0.25;
        saved.origin = [0.125, -0.25, 0.375, -0.5];
        saved.zoom_log2 = 1.0;
        saved.target = None;
        viewer.owner.stage_main(MainState {
            centre_revision: u32::MAX,
            ..viewer.owner.staged_snapshot().main
        });
        let before = navigation_transaction_state(&viewer);
        let error = viewer
            .apply_saved_view(&saved)
            .expect_err("the exhausted centre revision refuses a saved row");
        assert_eq!(
            error,
            AppError::Worker("owner centre revision is exhausted".to_string())
        );
        assert_eq!(navigation_transaction_state(&viewer), before);
    }

    /// A translation moves the picture and the crosshair together, because the point does not move.
    #[test]
    fn a_translation_carries_the_crosshair_with_its_feature() {
        let mut viewer = ViewerController::new(960).expect("canonical viewer");
        viewer.set_crosshair([60.0, -20.0]).expect("finite click");
        let before = viewer
            .crosshair_plane_px()
            .expect("a stored point projects");
        let delta = drag_delta_px_down([40.0, 25.0], REFERENCE_RECT, REFERENCE_GRID)
            .expect("a finite drag");
        viewer.pan_px(delta).expect("finite pan");
        let after = viewer
            .crosshair_plane_px()
            .expect("a stored point projects");
        // A drag right and down carries the content with it: `+x` on screen, `-y` up.
        assert!((after[0] - before[0] - delta[0]).abs() < 1.0e-6);
        assert!((after[1] - before[1] + delta[1]).abs() < 1.0e-6);
    }

    #[test]
    fn crosshair_survives_an_in_plane_object_turn_and_clears_on_a_tilt() {
        let mut viewer = ViewerController::new(960).expect("canonical viewer");
        let initial = viewer
            .take_reference_submission()
            .expect("the initial slice requests a reference");
        assert!(viewer.finish_reference_submission(initial.navigation.generation));
        viewer.set_crosshair([60.0, -20.0]).expect("finite click");
        assert!(viewer.crosshair_plane_px().is_some());
        let point = viewer
            .crosshair_centre_f64()
            .expect("stored crosshair has an ambient point");
        let mut object = viewer.requested().object_angles;
        object.rho_34 = 0.3;
        viewer
            .set_object_angles(object)
            .expect("valid in-plane object turn");
        let rotated_chart = ember_camera::project(
            &viewer.camera,
            viewer.camera_screen().expect("valid screen"),
            viewer
                .crosshair
                .as_ref()
                .expect("crosshair survives the in-plane turn"),
        )
        .expect("exact projection")
        .expect("stored point has new chart coordinates");
        assert!((rotated_chart[0] - 51.409_785_214_309_565).abs() <= 1.0e-3);
        assert!((rotated_chart[1] + 36.837_942_182_192_49).abs() <= 1.0e-3);
        let projected = viewer
            .crosshair_plane_px()
            .expect("the stored feature projects after an in-plane turn");
        assert!((projected[0] - 60.0).abs() <= 1.0e-3);
        assert!((projected[1] + 20.0).abs() <= 1.0e-3);
        assert_eq!(viewer.crosshair_centre_f64(), Some(point));
        assert_eq!(viewer.navigation_plane(), Some(viewer.checked_plane()));
        let rotation = viewer
            .take_reference_submission()
            .expect("the exact anchored rotation publishes its changed centre");
        assert!(viewer.finish_reference_submission(rotation.navigation.generation));

        let mut tilted = viewer.requested().object_angles;
        tilted.rho_13 += 0.3;
        viewer.set_object_angles(tilted).expect("valid slice tilt");
        assert!(viewer.crosshair_plane_px().is_none());
        assert!(viewer.take_reference_submission().is_some());
    }

    /// A box that is half the screen on its limiting side is exactly one zoom step.
    #[test]
    fn a_selection_box_zooms_by_its_limiting_ratio() {
        let half = box_zoom_delta_log2(
            [REFERENCE_RECT[0] / 2.0, REFERENCE_RECT[1] / 2.0],
            REFERENCE_RECT,
        )
        .expect("a half-screen box has a finite factor");
        assert!((half - 1.0).abs() < 1.0e-12);
        // A wide, short box is limited by its width, not by the side that would crop it.
        let wide = box_zoom_delta_log2(
            [REFERENCE_RECT[0] / 2.0, REFERENCE_RECT[1] / 8.0],
            REFERENCE_RECT,
        )
        .expect("a wide box has a finite factor");
        assert!((wide - 1.0).abs() < 1.0e-12);
        assert!(box_zoom_delta_log2([0.0, 10.0], REFERENCE_RECT).is_err());
        assert!(box_zoom_delta_log2([10.0, f64::NAN], REFERENCE_RECT).is_err());
    }

    #[test]
    fn an_exact_selection_box_uses_the_deepest_containing_quantum() {
        let mut viewer = ViewerController::new(REFERENCE_GRID).expect("canonical viewer");
        viewer.clear_crosshair();
        let edit = viewer
            .zoom_box([-240.0, -135.0], [240.0, 135.0])
            .expect("half-grid selection");
        assert_eq!(
            edit,
            NavigationEdit::Target {
                anchor_px_up: [0.0; 2],
                delta_log2: 1.0,
            }
        );
        assert_eq!(viewer.requested().zoom_log2, 1.0);
        assert_eq!(viewer.crosshair_plane_px(), Some([0.0; 2]));
    }

    /// Under four pixels on either side there is no box, so the gesture is the click it looked like.
    #[test]
    fn a_box_under_the_threshold_is_a_click() {
        assert!(is_box_selection([
            BOX_CLICK_THRESHOLD_PX,
            BOX_CLICK_THRESHOLD_PX
        ]));
        assert!(!is_box_selection([BOX_CLICK_THRESHOLD_PX - 0.001, 200.0]));
        assert!(!is_box_selection([200.0, 0.0]));
        assert!(!is_box_selection([f64::NAN, 200.0]));
    }

    /// A mapped click, pan, and zoom preserve the stored feature and its projected anchor.
    #[test]
    fn tilted_click_pan_and_zoom_keep_the_crosshair_on_its_feature() {
        let mut viewer = ViewerController::new([960, 540]).expect("canonical viewer");
        let mut view = ViewControls::MANDELBROT_FLAT;
        view.camera[0] = 0.13;
        view.camera[8] = -0.21;
        view.camera_translation = [0.2, -0.1, 0.3, -0.2, 0.15];
        view.camera_yaw = 0.17;
        view.camera_pitch = -0.12;
        viewer.set_view_controls(view).expect("tilted view");
        viewer.set_crosshair([120.0, -45.0]).expect("mapped click");
        let feature = viewer.crosshair_centre_f64().expect("stored feature facts");
        let clicked = viewer
            .crosshair_plane_px()
            .expect("clicked feature projects");
        assert!((clicked[0] - 120.0).abs() < 1.0e-9);
        assert!((clicked[1] + 45.0).abs() < 1.0e-9);

        let delta = drag_delta_px_down([40.0, 25.0], REFERENCE_RECT, REFERENCE_GRID)
            .expect("a finite drag");
        viewer.pan_px(delta).expect("mapped pan");
        let panned = viewer
            .crosshair_plane_px()
            .expect("panned feature projects");
        viewer.zoom_about_crosshair(3.0).expect("anchored zoom");
        let zoomed = viewer
            .crosshair_plane_px()
            .expect("zoomed feature projects");
        assert!((zoomed[0] - panned[0]).abs() < 1.0e-8);
        assert!((zoomed[1] - panned[1]).abs() < 1.0e-8);
        assert_eq!(viewer.crosshair_centre_f64(), Some(feature));
    }

    /// The scale control is absolute, refuses its own ends, and zooms about the stored target.
    #[test]
    fn the_scale_control_is_absolute_and_bounded() {
        let mut viewer = ViewerController::new([960, 540]).expect("canonical viewer");
        let target = viewer
            .crosshair_plane_px()
            .expect("the fresh viewer has its target");
        viewer
            .set_zoom_log2(12.5)
            .expect("a scale inside the range");
        let reached = viewer.requested().zoom_log2;
        assert!(
            (reached - 12.5).abs() <= f64::EPSILON * 12.5,
            "scale reached {reached} rather than 12.5"
        );
        let anchored = viewer
            .crosshair_plane_px()
            .expect("the target remains projected");
        assert!(
            anchored
                .iter()
                .zip(target)
                .all(|(after, before)| (*after - before).abs() < 1.0e-6),
            "the scale moved its target from {target:?} to {anchored:?}"
        );
        assert!(viewer.set_zoom_log2(SCALE_RANGE_LOG2[0] - 0.001).is_err());
        assert!(viewer.set_zoom_log2(SCALE_RANGE_LOG2[1] + 0.001).is_err());
        assert!(viewer.set_zoom_log2(f64::NAN).is_err());
    }

    #[test]
    fn the_anchor_is_canvas_centred_render_grid_pixels_with_y_up() {
        let centre = anchor_px_up(
            [REFERENCE_RECT[0] / 2.0, REFERENCE_RECT[1] / 2.0],
            REFERENCE_RECT,
            REFERENCE_GRID,
        )
        .expect("the canvas centre maps");
        assert!(centre[0].abs() < 1.0e-9 && centre[1].abs() < 1.0e-9);

        let right_edge = anchor_px_up(
            [REFERENCE_RECT[0], REFERENCE_RECT[1] / 2.0],
            REFERENCE_RECT,
            REFERENCE_GRID,
        )
        .expect("the right edge maps");
        assert!((right_edge[0] - 480.0).abs() < 1.0e-9 && right_edge[1].abs() < 1.0e-9);

        let top_edge = anchor_px_up(
            [REFERENCE_RECT[0] / 2.0, 0.0],
            REFERENCE_RECT,
            REFERENCE_GRID,
        )
        .expect("the top edge maps");
        assert!(top_edge[0].abs() < 1.0e-9 && (top_edge[1] - 270.0).abs() < 1.0e-9);

        let bottom_edge = anchor_px_up(
            [REFERENCE_RECT[0] / 2.0, REFERENCE_RECT[1]],
            REFERENCE_RECT,
            REFERENCE_GRID,
        )
        .expect("the bottom edge maps");
        assert!((bottom_edge[1] + 270.0).abs() < 1.0e-9);
    }

    #[test]
    fn a_non_unit_css_scale_is_applied_in_both_directions() {
        // CSS pixels are larger than grid pixels here, so the anchor shrinks; the device pixel
        // ratio of the page (1.667 when this geometry was measured) is not a term.
        let shrunk = anchor_px_up([800.0, 150.0], REFERENCE_RECT, REFERENCE_GRID)
            .expect("an interior point maps");
        let expected = [
            (800.0 - REFERENCE_RECT[0] / 2.0) * 960.0 / REFERENCE_RECT[0],
            (REFERENCE_RECT[1] / 2.0 - 150.0) * 540.0 / REFERENCE_RECT[1],
        ];
        assert!((shrunk[0] - expected[0]).abs() < 1.0e-9);
        assert!((shrunk[1] - expected[1]).abs() < 1.0e-9);
        assert!((shrunk[0] - 270.884_516_877_356).abs() < 1.0e-9);
        assert!((shrunk[1] - 129.207_729_452_198).abs() < 1.0e-9);

        // A canvas laid out smaller than its grid grows the anchor by the same rule.
        let grown = anchor_px_up([480.0, 135.0], [480.0, 270.0], REFERENCE_GRID)
            .expect("a half-size layout maps");
        assert!((grown[0] - 480.0).abs() < 1.0e-9 && grown[1].abs() < 1.0e-9);
    }

    #[test]
    fn drag_scales_to_the_grid_and_leaves_the_dom_y_flip_to_the_controller() {
        let delta = drag_delta_px_down([100.0, 50.0], REFERENCE_RECT, REFERENCE_GRID)
            .expect("a finite drag maps");
        assert!((delta[0] - 100.0 * 960.0 / REFERENCE_RECT[0]).abs() < 1.0e-9);
        assert!((delta[1] - 50.0 * 540.0 / REFERENCE_RECT[1]).abs() < 1.0e-9);
        assert!(delta[1] > 0.0, "DOM-down y survives the scale unflipped");
    }

    #[test]
    fn a_degenerate_rectangle_or_grid_is_refused_rather_than_dividing() {
        assert!(anchor_px_up([1.0, 1.0], [0.0, 575.0], REFERENCE_GRID).is_err());
        assert!(anchor_px_up([1.0, 1.0], [1_022.8, f64::NAN], REFERENCE_GRID).is_err());
        assert!(anchor_px_up([f64::INFINITY, 1.0], REFERENCE_RECT, REFERENCE_GRID).is_err());
        assert!(anchor_px_up([1.0, 1.0], REFERENCE_RECT, [960, 0]).is_err());
        assert!(drag_delta_px_down([1.0, 1.0], [-4.0, 4.0], REFERENCE_GRID).is_err());
    }

    #[test]
    fn pointer_zoom_and_dom_drag_stage_smooth_hot_state() {
        let mut viewer = ViewerController::new(960).expect("canonical viewer");
        let NavigationEdit::Zoom {
            delta_log2,
            anchor_px_up,
        } = apply_anchored_zoom(&mut viewer, 1.0, [20.0, -10.0])
        else {
            panic!("anchored zoom returned a non-zoom edit");
        };
        assert_eq!(delta_log2, 1.0);
        assert!(
            (anchor_px_up[0] - 20.0).abs() <= ember_camera::PROJECT_PIXEL_TOLERANCE_PIXELS
                && (anchor_px_up[1] + 10.0).abs() <= ember_camera::PROJECT_PIXEL_TOLERANCE_PIXELS
        );
        viewer.drag_pan([5.0, 7.0]).expect("finite drag");
        let hot = viewer.drain_hot([960, 540]).expect("valid pose");
        assert_eq!(hot.state.hot.zoom_log2, 1.0);
        assert!(
            (hot.state.hot.centre_from_reference_px[0] - 15.0).abs()
                <= ember_camera::PROJECT_PIXEL_TOLERANCE_PIXELS
                && (hot.state.hot.centre_from_reference_px[1] + 3.0).abs()
                    <= ember_camera::PROJECT_PIXEL_TOLERANCE_PIXELS
        );
        // A drain reads the controls; it has no time argument and cannot invent an angle.
        assert_eq!(hot.pose.view, ViewControls::MANDELBROT_FLAT);
    }

    #[test]
    fn a_sub_half_quantum_wheel_delta_leaves_the_camera_record_untouched() {
        let mut viewer = ViewerController::new(REFERENCE_GRID).expect("canonical viewer");
        let camera_before = viewer.camera;
        let requested_before = viewer.requested();
        let displacement_count_before = viewer.reference_displacement_calculation_count();
        let delta_log2 = 0.49 / f64::from(ember_camera::EXPONENT_QUANTA_PER_OCTAVE);
        let NavigationEdit::Zoom {
            delta_log2,
            anchor_px_up,
        } = apply_anchored_zoom(&mut viewer, delta_log2, [137.0, -64.0])
        else {
            panic!("sub-half-quantum input returned a non-zoom edit");
        };
        assert_eq!(delta_log2, 0.0);
        assert!(
            (anchor_px_up[0] - 137.0).abs() <= ember_camera::PROJECT_PIXEL_TOLERANCE_PIXELS
                && (anchor_px_up[1] + 64.0).abs() <= ember_camera::PROJECT_PIXEL_TOLERANCE_PIXELS
        );
        assert_eq!(viewer.camera, camera_before);
        assert_eq!(viewer.requested(), requested_before);
        assert_eq!(
            viewer.reference_displacement_calculation_count(),
            displacement_count_before
        );
    }

    #[test]
    fn unchanged_refreshes_reuse_one_checked_plane() {
        let mut viewer = ViewerController::new([960, 540]).expect("canonical viewer");
        let initial_plane = viewer.checked_plane;
        assert_eq!(viewer.plane_constructions, 1);

        for _ in 0..120 {
            let frame = viewer.drain_hot([960, 540]).expect("unchanged refresh");
            assert_eq!(frame.plane, initial_plane);
        }
        assert_eq!(viewer.plane_constructions, 1);

        let mut angles = viewer.requested().object_angles;
        angles.rho_13 = 0.25;
        viewer.set_object_angles(angles).expect("changed angles");
        let changed_plane = viewer.drain_hot([960, 540]).expect("changed refresh").plane;
        assert_ne!(changed_plane, initial_plane);
        assert_eq!(viewer.plane_constructions, 2);

        viewer.set_object_angles(angles).expect("unchanged angles");
        viewer.drain_hot([960, 540]).expect("unchanged refresh");
        assert_eq!(viewer.plane_constructions, 2);
    }

    #[test]
    fn viewer_refresh_reuses_the_checked_map_until_one_key_field_changes() {
        let mut viewer = ViewerController::new(REFERENCE_GRID).expect("canonical viewer");
        assert_eq!(viewer.map_constructions.get(), 0);

        for _ in 0..120 {
            let frame = viewer.drain_hot(REFERENCE_GRID).expect("unchanged refresh");
            assert_eq!(
                viewer.screen_map(REFERENCE_GRID).expect("refresh stamp"),
                frame.pose.map
            );
        }
        assert_eq!(
            viewer.map_constructions.get(),
            1,
            "120 HOT maps and 120 refresh stamps share one checked construction"
        );

        let mut view = viewer.requested().view;
        view.camera_yaw += 0.125;
        viewer
            .set_view_controls(view)
            .expect("changed VIEW controls");
        viewer.drain_hot(REFERENCE_GRID).expect("changed VIEW map");
        assert_eq!(viewer.map_constructions.get(), 2);

        apply_anchored_zoom(&mut viewer, 1.0, [0.0; 2]);
        viewer
            .drain_hot(REFERENCE_GRID)
            .expect("changed zoom frame");
        assert_eq!(viewer.map_constructions.get(), 3);

        let mut object = viewer.requested().object_angles;
        object.rho_13 = 0.125;
        viewer.set_object_angles(object).expect("changed object");
        viewer
            .drain_hot(REFERENCE_GRID)
            .expect("changed object map");
        assert_eq!(viewer.map_constructions.get(), 4);

        viewer.drain_hot([800, 600]).expect("changed extent map");
        assert_eq!(viewer.map_constructions.get(), 5);

        let mut signed_zero_view = viewer.requested().view;
        signed_zero_view.camera_pitch = -0.0;
        viewer
            .set_view_controls(signed_zero_view)
            .expect("signed-zero VIEW controls");
        viewer.drain_hot([800, 600]).expect("signed-zero VIEW map");
        assert_eq!(viewer.map_constructions.get(), 6);
    }

    #[test]
    fn screen_map_cache_retains_three_extents_and_promotes_hits() {
        let viewer = ViewerController::new(REFERENCE_GRID).expect("canonical viewer");
        let extents = [REFERENCE_GRID, [480, 270], [120, 68], [800, 600]];

        for extent in extents[..3].iter().copied() {
            viewer.screen_map(extent).expect("initial map");
        }
        assert_eq!(viewer.map_construction_count(), 3);

        viewer.screen_map(extents[0]).expect("promoted hot map");
        viewer.screen_map(extents[3]).expect("fourth map");
        viewer.screen_map(extents[0]).expect("retained hot map");
        assert_eq!(viewer.map_construction_count(), 4);

        viewer.screen_map(extents[1]).expect("evicted cold map");
        assert_eq!(viewer.map_construction_count(), 5);
    }

    #[test]
    fn footprint_cache_is_bit_exact_on_object_view_and_extent() {
        let mut viewer = ViewerController::new(REFERENCE_GRID).expect("canonical viewer");
        set_close_measured_row(&mut viewer);
        assert_eq!(viewer.footprint_construction_count(), 0);
        let first = viewer
            .scene_footprint(REFERENCE_GRID)
            .expect("close footprint");
        assert_eq!(viewer.footprint_construction_count(), 1);
        for _ in 0..8 {
            assert_eq!(
                viewer
                    .scene_footprint(REFERENCE_GRID)
                    .expect("cached footprint"),
                first
            );
            viewer
                .backdrop_map(REFERENCE_GRID)
                .expect("cached backdrop");
        }
        assert_eq!(viewer.footprint_construction_count(), 1);

        apply_anchored_zoom(&mut viewer, 1.0, [0.0; 2]);
        assert_eq!(
            viewer
                .scene_footprint(REFERENCE_GRID)
                .expect("zoom-invariant footprint"),
            first
        );
        assert_eq!(viewer.footprint_construction_count(), 1);

        let mut view = viewer.requested().view;
        view.height_scale = 3.5;
        viewer.set_view_controls(view).expect("changed height");
        viewer
            .scene_footprint(REFERENCE_GRID)
            .expect("changed-view footprint");
        assert_eq!(viewer.footprint_construction_count(), 2);
        viewer
            .scene_footprint([800, 600])
            .expect("changed-extent footprint");
        assert_eq!(viewer.footprint_construction_count(), 3);

        let mut signed_zero = viewer.requested().view;
        signed_zero.camera_translation[4] = -0.0;
        viewer
            .set_view_controls(signed_zero)
            .expect("signed-zero view");
        viewer
            .scene_footprint([800, 600])
            .expect("bit-distinct footprint key");
        assert_eq!(viewer.footprint_construction_count(), 4);
    }

    #[test]
    fn footprint_cache_retains_the_three_refresh_extents() {
        let mut viewer = ViewerController::new(REFERENCE_GRID).expect("canonical viewer");
        set_close_measured_row(&mut viewer);
        let refresh_extents = [REFERENCE_GRID, [480, 270], [120, 68]];

        for extent in refresh_extents {
            viewer.scene_footprint(extent).expect("refresh footprint");
        }
        assert_eq!(viewer.footprint_construction_count(), 3);

        for _ in 0..8 {
            for extent in refresh_extents {
                viewer
                    .scene_footprint(extent)
                    .expect("retained refresh footprint");
            }
        }
        assert_eq!(viewer.footprint_construction_count(), 3);

        viewer
            .scene_footprint(refresh_extents[0])
            .expect("promoted hot footprint");
        viewer
            .scene_footprint([800, 600])
            .expect("fourth footprint");
        viewer
            .scene_footprint(refresh_extents[0])
            .expect("retained hot footprint");
        assert_eq!(viewer.footprint_construction_count(), 4);

        viewer
            .scene_footprint(refresh_extents[1])
            .expect("evicted cold footprint");
        assert_eq!(viewer.footprint_construction_count(), 5);
    }

    #[test]
    fn each_object_and_view_scalar_requires_a_footprint_recompute() {
        let mut viewer = ViewerController::new(REFERENCE_GRID).expect("canonical viewer");
        set_close_measured_row(&mut viewer);
        let base_object = viewer.requested().object_angles;
        let base_view = viewer.requested().view;
        viewer
            .scene_footprint(REFERENCE_GRID)
            .expect("base footprint");
        assert_eq!(viewer.footprint_construction_count(), 1);

        for scalar in 0..26 {
            viewer
                .set_object_angles(base_object)
                .expect("restore base object");
            viewer
                .set_view_controls(base_view)
                .expect("restore base view");
            viewer
                .scene_footprint(REFERENCE_GRID)
                .expect("cached base footprint");
            let before = viewer.footprint_construction_count();

            if scalar < 6 {
                let mut values = base_object.as_array();
                values[scalar] -= 1.0e-6;
                viewer
                    .set_object_angles(object_angles_from_array(values))
                    .expect("changed object scalar");
            } else {
                let mut values = base_view.as_array();
                values[scalar - 6] -= 1.0e-6;
                viewer
                    .set_view_controls(view_controls_from_array(values))
                    .expect("changed view scalar");
            }
            viewer
                .scene_footprint(REFERENCE_GRID)
                .expect("changed-scalar footprint");
            assert_eq!(
                viewer.footprint_construction_count(),
                before + 1,
                "scalar {scalar} reused the base cache entry"
            );
        }
    }

    #[test]
    fn backdrop_map_copies_the_cached_main_rows_and_adds_only_its_apron() {
        let mut viewer = ViewerController::new(REFERENCE_GRID).expect("canonical viewer");
        set_close_measured_row(&mut viewer);
        let PoseMap::Mapped(main) = viewer.screen_map(REFERENCE_GRID).expect("main map") else {
            panic!("measured row is mapped");
        };
        assert_eq!(main.apron_scale.to_bits(), 1.0_f64.to_bits());
        assert_eq!(viewer.map_construction_count(), 1);
        let Some(PoseMap::Mapped(backdrop)) =
            viewer.backdrop_map(REFERENCE_GRID).expect("backdrop map")
        else {
            panic!("close measured row requests a backdrop");
        };
        assert_eq!(backdrop.rows, main.rows);
        assert_eq!(backdrop.inverse, main.inverse);
        assert_eq!(backdrop.condition_number, main.condition_number);
        assert_eq!(backdrop.apron_scale.to_bits(), 2.0_f64.to_bits());
        assert_eq!(viewer.footprint_construction_count(), 1);
        assert_eq!(
            viewer
                .scene_footprint(REFERENCE_GRID)
                .expect("cached footprint")
                .apron_scale
                .to_bits(),
            2.0_f64.to_bits()
        );
        assert_eq!(viewer.footprint_construction_count(), 1);
        assert_eq!(
            viewer.map_construction_count(),
            1,
            "the backdrop copy reuses the extent-keyed main cache slot"
        );
    }

    #[test]
    fn second_measured_row_requests_the_smallest_qualifying_backdrop() {
        let mut viewer = ViewerController::new(REFERENCE_GRID).expect("canonical viewer");
        set_close_measured_row(&mut viewer);
        let Some(PoseMap::Mapped(backdrop)) =
            viewer.backdrop_map(REFERENCE_GRID).expect("backdrop map")
        else {
            panic!("measured row requests a backdrop");
        };
        assert_eq!(backdrop.apron_scale.to_bits(), 2.0_f64.to_bits());
        let PoseMap::Mapped(main) = viewer.screen_map(REFERENCE_GRID).expect("main map") else {
            panic!("measured row is mapped");
        };
        assert_eq!(main.apron_scale.to_bits(), 1.0_f64.to_bits());
    }

    #[test]
    fn first_measured_row_needs_no_backdrop_at_positive_height() {
        let mut viewer = ViewerController::new(REFERENCE_GRID).expect("canonical viewer");
        viewer
            .set_object_angles(ObjectAngles::JULIA)
            .expect("Julia object angles");
        viewer
            .set_view_controls(ViewControls {
                height_scale: 2.165,
                distance_five: 8.0,
                ..ViewControls::NEUTRAL
            })
            .expect("measured relief view");
        assert_eq!(
            viewer
                .backdrop_map(REFERENCE_GRID)
                .expect("measured footprint"),
            None
        );
    }

    #[test]
    fn flat_view_never_constructs_a_distinct_backdrop_map() {
        let viewer = ViewerController::new(REFERENCE_GRID).expect("canonical viewer");
        let main = viewer.screen_map(REFERENCE_GRID).expect("flat main map");
        assert_eq!(
            viewer.backdrop_map(REFERENCE_GRID).expect("flat footprint"),
            None
        );
        assert_eq!(
            viewer.screen_map(REFERENCE_GRID).expect("cached flat map"),
            main
        );
        assert_eq!(viewer.map_construction_count(), 1);
    }

    #[test]
    fn shipped_presets_refuse_sub_threshold_backdrops() {
        let mut viewer = ViewerController::new(REFERENCE_GRID).expect("canonical viewer");
        let backdrop_extent = [REFERENCE_GRID[0] / 2, REFERENCE_GRID[1] / 2];
        for row in PRESET_ROWS {
            viewer.apply_preset(row).expect("relief preset is valid");
            let footprint = viewer
                .scene_footprint(backdrop_extent)
                .expect("preset footprint");
            assert_eq!(
                footprint.apron_scale.to_bits(),
                1.0_f64.to_bits(),
                "{} footprint",
                row.name
            );
            assert!(
                footprint.uncovered_fraction < 40.0 / 3969.0,
                "{} has a policy-significant uncovered share of {}",
                row.name,
                footprint.uncovered_fraction
            );
            assert!(
                viewer
                    .backdrop_map(backdrop_extent)
                    .expect("preset backdrop")
                    .is_none(),
                "{} backdrop",
                row.name
            );
        }
    }

    #[test]
    fn drained_hot_pose_zoom_matches_the_requested_zoom() {
        let mut viewer = ViewerController::new(REFERENCE_GRID).expect("canonical viewer");
        apply_anchored_zoom(&mut viewer, 3.25, [11.0, -7.0]);
        let frame = viewer.drain_hot(REFERENCE_GRID).expect("zoomed HOT frame");
        assert_eq!(
            frame.pose.zoom_log2.to_bits(),
            viewer.requested().zoom_log2.to_bits()
        );
    }

    #[test]
    #[ignore = "measurement harness"]
    #[allow(
        clippy::print_stderr,
        reason = "the explicitly selected performance harness reports construction counts"
    )]
    fn measures_viewer_refresh_map_constructions_before_after() {
        let mut viewer = ViewerController::new(REFERENCE_GRID).expect("canonical viewer");
        let preview_extent = [120, 68];
        for _ in 0..120 {
            viewer.drain_hot(preview_extent).expect("unchanged HOT map");
            viewer
                .screen_map(REFERENCE_GRID)
                .expect("unchanged stamp map");
        }
        let before_constructions = 240;
        let after_constructions = viewer.map_constructions.get();
        assert_eq!(after_constructions, 2);
        eprintln!(
            "PF-L5 viewer_refreshes=120 before_constructions={before_constructions} after_constructions={after_constructions}"
        );
    }

    #[test]
    fn cached_navigation_mirror_matches_the_owner_after_edits_and_acceptance() {
        let mut viewer = ViewerController::new([960, 540]).expect("canonical viewer");
        assert_eq!(
            viewer.navigation_centre_f64(),
            viewer
                .navigation_centre()
                .expect("configured centre")
                .to_f64_mirror()
        );

        apply_anchored_zoom(&mut viewer, 1.0, [37.0, -19.0]);
        viewer.drag_pan([8.0, -5.0]).expect("finite pan");
        assert_eq!(
            viewer.navigation_centre_f64(),
            viewer
                .navigation_centre()
                .expect("configured centre")
                .to_f64_mirror()
        );

        let accepted = viewer.navigation_centre().expect("configured centre");
        let plane = viewer.checked_plane;
        viewer
            .configure_navigation_context(&accepted, &accepted, plane)
            .expect("accepted context");
        assert_eq!(
            viewer.navigation_centre_f64(),
            viewer
                .navigation_centre()
                .expect("configured centre")
                .to_f64_mirror()
        );
    }

    #[test]
    fn requested_controls_do_not_snap_back_on_drains() {
        let mut viewer = ViewerController::new(800).expect("canonical viewer");
        viewer
            .set_plane_angles(PlaneAngles {
                theta_1: 0.4,
                theta_2: 0.7,
            })
            .expect("finite angles");
        viewer.set_iteration_cap(2_048).expect("valid cap");
        viewer.set_palette(PaletteId::Ice).expect("valid palette");
        let relief = preset_row(2).expect("the relief row exists").view;
        viewer
            .set_view_controls(relief)
            .expect("the relief row is in range");
        let first = viewer.drain_hot([800, 600]).expect("first drain");
        let second = viewer.drain_main().expect("main drain");
        assert!(second.epoch > first.state.epoch);
        assert_eq!(viewer.requested().iteration_cap, 2_048);
        assert_eq!(
            viewer.requested().precision_mode,
            PrecisionMode::PictureFast
        );
        assert_eq!(viewer.requested().palette, PaletteId::Ice);
        assert_eq!(viewer.requested().view, relief);
        assert_eq!(second.main.requested_iter_cap, 2_048);
        assert_eq!(
            second.main.precision_mode,
            PrecisionMode::PictureFast as u32
        );
        assert_eq!(second.main.palette_id, PaletteId::Ice as u32);
    }

    #[test]
    fn precision_mode_defaults_fast_and_changes_main_generation() {
        let mut viewer = ViewerController::new(800).expect("canonical viewer");
        assert_eq!(
            viewer.requested().precision_mode,
            PrecisionMode::PictureFast
        );
        let before = viewer.drain_hot([800, 600]).expect("initial frame");
        viewer
            .set_precision_mode(PrecisionMode::Deterministic)
            .expect("mode change");
        let after = viewer.drain_main().expect("mode main");
        assert!(after.main.centre_revision > before.state.main.centre_revision);
        assert_eq!(
            after.main.precision_mode,
            PrecisionMode::Deterministic as u32
        );
        let submission = viewer
            .take_reference_submission()
            .expect("mode change requests a reference");
        assert_eq!(submission.navigation.precision_mode, 0);
        assert_eq!(
            submission.navigation.centre.precision_bits,
            NAVIGATION_PRECISION_BITS
        );
        assert_eq!(
            viewer
                .reference_centre()
                .expect("fixed-width reference")
                .precision_bits,
            NAVIGATION_PRECISION_BITS
        );
        assert_ne!(
            submission.reason.bits() & OrbitReason::PRECISION_MODE_CHANGE.bits(),
            0
        );
    }

    #[test]
    fn legacy_width_row_zero_reuses_the_exact_boot_publication() {
        const LEGACY_SAVED_WIDTH_BITS: u32 = 1_024;

        let mut viewer = ViewerController::new(REFERENCE_GRID).expect("canonical viewer");
        viewer
            .configure_navigation_precision(PrecisionMode::PictureFast, PICTURE_FAST_EDIT_BUDGET)
            .expect("the boot precision marker is valid");
        let initial = viewer
            .take_reference_submission()
            .expect("boot publishes generation one");
        viewer.clear_crosshair();
        let camera_before = viewer.camera;
        let revision_before = viewer.owner.staged_snapshot().main.centre_revision;

        let mut row =
            crate::saved::saved_view_from_preset(PRESET_ROWS[0]).expect("row zero is valid");
        row.centre.precision_bits = LEGACY_SAVED_WIDTH_BITS;
        row.target
            .as_mut()
            .expect("row zero carries the boot target")
            .precision_bits = LEGACY_SAVED_WIDTH_BITS;
        viewer
            .apply_saved_view(&row)
            .expect("the legacy-width row is the boot view");

        assert_eq!(viewer.camera, camera_before);
        assert_eq!(
            viewer.latest_requested_generation(),
            initial.navigation.generation
        );
        assert_eq!(
            viewer.owner.staged_snapshot().main.centre_revision,
            revision_before
        );
        assert_eq!(viewer.navigation_pending_depth(), 0);
        assert!(viewer.accept_navigation_without_orbit(
            initial.navigation.generation,
            initial.navigation.centre_revision,
        ));

        viewer.pan_px([1.0, 0.0]).expect("one real edit");
        let moved = viewer
            .take_reference_submission()
            .expect("the real edit publishes once");
        assert_eq!(
            moved.navigation.generation,
            initial.navigation.generation + 1
        );
        assert_eq!(
            moved.navigation.centre_revision,
            initial.navigation.centre_revision + 1
        );
        assert!(!viewer.accept_navigation_without_orbit(
            initial.navigation.generation,
            initial.navigation.centre_revision,
        ));
        assert!(viewer.accept_navigation_without_orbit(
            moved.navigation.generation,
            moved.navigation.centre_revision,
        ));
    }

    #[test]
    fn a_preset_is_a_row_of_controls_and_leaves_the_others_alone() {
        let mut viewer = ViewerController::new(640).expect("canonical viewer");
        viewer.set_iteration_cap(1_024).expect("valid cap");
        viewer.set_palette(PaletteId::Ember).expect("valid palette");
        let julia = preset_row(1).expect("the Julia row exists");
        viewer
            .apply_preset(julia)
            .expect("the Julia row is in range");
        let frame = viewer.drain_hot([640, 480]).expect("valid frame");
        // The seed axes are pinned; a row moves angles and an origin, never an axis.
        assert_eq!(frame.state.main.plane_axis_a, 2);
        assert_eq!(frame.state.main.plane_axis_b, 3);
        assert_eq!(frame.state.main.plane_origin_f64, [0.0, 0.0, -0.8, 0.156]);
        assert_eq!(
            frame.state.main.centre_f64,
            frame.state.main.plane_origin_f64
        );
        assert_eq!(frame.state.main.requested_iter_cap, 1_024);
        assert_eq!(frame.state.main.palette_id, PaletteId::Ember as u32);
        // The quarter turn carries the one seed onto the Julia pair.
        assert_eq!(frame.plane.basis_u[0], 1.0);
        assert!(frame.plane.basis_u[2].abs() <= f32::EPSILON);
        assert_eq!(frame.plane.basis_v[1], 1.0);
    }

    #[test]
    fn every_preset_row_is_a_reachable_control_position() {
        // A preset that a control cannot express or leave would be a mode in disguise.
        let mut viewer = ViewerController::new(640).expect("canonical viewer");
        for (index, row) in PRESET_ROWS.iter().enumerate() {
            let id = u32::try_from(index).expect("four rows fit u32");
            assert_eq!(preset_row(id), Some(*row));
            viewer.apply_preset(*row).expect("every row is in range");
            let requested = viewer.requested();
            assert_eq!(requested.view, row.view);
            assert_eq!(requested.plane_origin, row.plane_origin);
            assert_eq!(requested.object_angles, row.object_angles);
            assert!(row.view.is_valid());
        }
        let past_end = u32::try_from(PRESET_ROWS.len()).expect("four rows fit u32");
        assert_eq!(preset_row(past_end), None);
        // Leaving a row is one control move, not a mode switch.
        viewer
            .set_view_controls(ViewControls {
                height_scale: 0.5,
                ..viewer.requested().view
            })
            .expect("a half-height row is in range");
        assert!((viewer.requested().view.height_scale - 0.5).abs() < f64::EPSILON);
    }

    #[test]
    fn partial_controls_publish_coherent_undrained_navigation_fields() {
        let mut viewer = ViewerController::new(800).expect("canonical viewer");
        apply_anchored_zoom(&mut viewer, 2.0, [24.0, -12.0]);
        viewer.set_palette(PaletteId::Ice).expect("valid palette");
        let navigation_hot = viewer.published_hot();
        viewer
            .set_plane_angles(PlaneAngles {
                theta_1: 0.2,
                theta_2: -0.3,
            })
            .expect("finite angles");
        let expected_displacement = ember_camera::reference_displacement(
            &viewer.camera,
            &viewer.reference_centre,
            viewer.camera_screen().expect("valid screen"),
        )
        .expect("exact displacement");
        viewer.set_iteration_cap(1_024).expect("valid cap");
        let frame = viewer.drain_hot([800, 600]).expect("valid frame");
        assert_eq!(frame.state.hot.zoom_log2, 2.0);
        assert_eq!(
            frame.state.hot.centre_from_reference_px,
            expected_displacement
        );
        assert_ne!(
            expected_displacement,
            navigation_hot.centre_from_reference_px
        );
        assert_eq!(frame.state.main.palette_id, PaletteId::Ice as u32);
        assert_eq!(frame.state.main.requested_iter_cap, 1_024);
        assert_eq!(frame.state.main.centre_revision, 4);
    }

    #[test]
    fn preset_rows_are_exact_identity_maps_and_neutral_mandelbrot_is_edge_on() {
        let mut viewer = ViewerController::new([640, 480]).expect("canonical viewer");
        for row in [PRESET_ROWS[0], PRESET_ROWS[1]] {
            viewer.apply_preset(row).expect("preset is valid");
            assert_eq!(
                viewer.screen_map([640, 480]).expect("preset map"),
                PoseMap::Mapped(ember_julibrot_math::Homography::IDENTITY)
            );
        }
        viewer
            .set_object_angles(ObjectAngles::IDENTITY)
            .expect("identity object");
        viewer
            .set_view_controls(ViewControls::NEUTRAL)
            .expect("neutral camera is physical edge-on");
        assert_eq!(
            viewer.screen_map([640, 480]).expect("edge-on is a state"),
            PoseMap::EdgeOn
        );
        for row in [PRESET_ROWS[2], PRESET_ROWS[3]] {
            assert_eq!(row.view.camera[0], 0.6);
            assert_eq!(row.view.camera[8], 0.97);
        }
    }
}
