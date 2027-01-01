use super::*;

impl BrowserFrameLoop {
    /// Observe the start of continuous visible lag, including edits before MAIN drains.
    pub fn observe_stale_since(&self, viewer: &ViewerController) -> Option<u64> {
        let entry = self.present_facts_ref().presentation_ledger.iter().last()?;
        self.presented_scene_id?;
        if entry.warp_kind != ember_julibrot_present::WarpKind::HoldStale
            && entry.details.request_revision == Some(viewer.requested_revision())
            && !self.presented_view_is_stale(viewer)
            && entry.details.palette_id == viewer.requested().palette as u32
        {
            return None;
        }
        if self.stale_since_us.get().is_none() {
            self.stale_since_us
                .set(super::reference::monotonic_now_us());
        }
        self.stale_since_us.get()
    }

    /// Observed lower bound for continuous stale display at this snapshot.
    #[must_use]
    pub fn stale_age_ms(&self, viewer: &ViewerController) -> Option<f64> {
        crate::facts::observed_age_ms(
            self.observe_stale_since(viewer),
            super::reference::monotonic_now_us(),
        )
    }

    fn current_placement(
        &self,
        viewer: &ViewerController,
        entry: &ember_julibrot_present::PresentationLedgerEntry,
        stamp: ViewStamp,
    ) -> bool {
        let request = viewer.requested();
        let d = &entry.details;
        self.stopped_error().is_none()
            && entry.scene_id.is_some()
            && matches!(
                entry.warp_kind,
                ember_julibrot_present::WarpKind::AnchorHomography
                    | ember_julibrot_present::WarpKind::ReliefRedraw
            )
            && !d.edge_on
            && d.request_revision == Some(viewer.requested_revision())
            && d.palette_id == request.palette as u32
            && d.source_policy == Some(request.precision_mode.as_str())
            && d.scene_cap == Some(self.plan.delivered_max_iter)
            && self.plan.requested_max_iter == request.iteration_cap
            && stamp.render_equivalent(self.view_stamp(viewer))
    }

    /// Whether the last actual draw placed the current selection.
    #[must_use]
    pub fn presentation_current(&self, viewer: &ViewerController) -> bool {
        self.present_facts_ref()
            .presentation_ledger
            .iter()
            .last()
            .zip(self.presented_view)
            .is_some_and(|(entry, stamp)| {
                self.presented_scene_id == entry.scene_id
                    && self.current_placement(viewer, entry, stamp)
            })
    }

    /// Return attribution only once both matching events have arrived.
    #[must_use]
    pub fn captured_presentation(
        &self,
        viewer: &ViewerController,
    ) -> Option<(&ember_julibrot_present::PresentationLedgerEntry, bool)> {
        self.frame_capture.ready()?;
        let (entry, stamp) = self.frame_capture.presented.as_ref()?;
        Some((entry, self.current_placement(viewer, entry, *stamp)))
    }

    pub(super) fn main_epoch(&self) -> u64 {
        self.owner_epoch
    }

    /// Borrows immutable presentation facts, including the fixed-capacity position ledger.
    #[must_use]
    pub fn present_facts_ref(&self) -> &ember_julibrot_present::PresentFacts {
        self.presenter.facts_ref()
    }

    /// Returns the newest kernel arithmetic receipt.
    #[must_use]
    pub const fn dispatch_facts(&self) -> Option<DispatchFacts> {
        self.last_dispatch
    }

    /// Returns current worker ownership and credit facts.
    #[must_use]
    pub fn worker_facts(&self) -> WorkerFacts {
        self.worker_service().facts()
    }

    /// Returns whether cooperative refresh work remains.
    #[must_use]
    pub fn pending(&self, runtime: &BrowserRuntime, viewer: &ViewerController) -> bool {
        let present = self.presenter.facts_ref();
        self.loop_state.needs_refresh(
            present.in_flight_scene_id.is_some(),
            runtime.has_pending_surface(),
            self.worker_service().pending_request_depth() != 0
                || !self.submitted_references.is_empty()
                || present.scene_fill_due,
            self.presented_view_is_stale(viewer),
        )
    }

    /// Selects automatic or button-driven scene refinement without changing the current pose.
    pub fn set_scene_mode(&mut self, mode: super::SceneMode) {
        let has_scene = self.presenter.facts_ref().completed_scene_id.is_some();
        self.loop_state
            .set_scene_mode(mode, self.main.generation_applied, has_scene);
        self.prepared_level = None;
    }

    /// Returns the current automatic or manual scene policy.
    #[must_use]
    pub const fn scene_mode(&self) -> super::SceneMode {
        self.loop_state.scene_mode()
    }

    /// Reports a manual pose change not yet covered by a completed requested scene.
    #[must_use]
    pub const fn scene_update_pending(&self) -> bool {
        self.loop_state.scene_update_pending()
    }

    /// Returns how many draft levels an accepted better warp made unnecessary.
    #[must_use]
    pub const fn draft_skipped_count(&self) -> u64 {
        self.loop_state.draft_skipped_count()
    }

    /// Returns the stable reason for the most recent direct-to-Final decision.
    #[must_use]
    pub const fn last_draft_skip_reason(&self) -> Option<&'static str> {
        self.loop_state.last_draft_skip_reason()
    }

    /// Returns why the refinement ladder stood down without delivering the requested view.
    ///
    /// This is absent in every ordinary state, including a hold: a hold says replacement work is
    /// coming, and this says it is not. A reader that sees refinement idle while the presented view
    /// is still stale has here the one sentence that distinguishes a finished picture from a
    /// refused one.
    #[must_use]
    pub const fn scene_refusal_reason(&self) -> Option<&'static str> {
        self.loop_state.scene_refusal()
    }

    /// Returns the count of transient fence refusals this session survived.
    #[must_use]
    pub const fn transient_refusals(&self) -> u32 {
        self.loop_state.transient_refusals()
    }

    /// Returns the newest transient fence refusal, rendered as its typed text.
    #[must_use]
    pub fn last_transient_refusal(&self) -> Option<String> {
        self.loop_state
            .last_transient()
            .map(std::string::ToString::to_string)
    }

    /// Returns the newest transient refusal without allocating display text.
    #[must_use]
    pub const fn last_transient_error(&self) -> Option<&AppError> {
        self.loop_state.last_transient()
    }

    /// Returns the latched stopping refusal without allocating display text.
    #[must_use]
    pub const fn stopped_error(&self) -> Option<&AppError> {
        self.loop_state.stopped()
    }

    /// Returns cached transient-refusal text with no display allocation.
    #[must_use]
    pub fn last_transient_text(&self) -> Option<std::sync::Arc<str>> {
        self.loop_state
            .last_transient_text()
            .map(std::sync::Arc::clone)
    }

    /// Returns cached stopping-refusal text with no display allocation.
    #[must_use]
    pub fn stopped_text(&self) -> Option<std::sync::Arc<str>> {
        self.loop_state.stopped_text().map(std::sync::Arc::clone)
    }

    /// Returns the latched terminal cause once the loop has stopped.
    #[must_use]
    pub fn stopped_reason(&self) -> Option<String> {
        self.loop_state
            .stopped()
            .map(std::string::ToString::to_string)
    }

    /// Returns the status of the most recent completed refresh turn.
    #[must_use]
    pub const fn last_status(&self) -> RefreshStatus {
        self.last_status
    }

    /// Reports whether a progressive level is due or has a scene fence pending.
    #[must_use]
    pub const fn refinement_pending(&self) -> bool {
        self.loop_state.refinement_pending()
    }

    /// Returns the depth of orbit requests main has handed to the producer.
    ///
    /// Without this the page cannot separate a producer that never admits from an app that
    /// never submits: both leave the credit ledger and the worker facts epoch frozen while the
    /// refresh loop keeps turning.
    #[must_use]
    pub fn worker_request_depth(&self) -> u32 {
        self.worker_service().pending_request_depth()
    }

    /// Returns how many submitted references the app is still waiting on.
    #[must_use]
    pub fn outstanding_reference_count(&self) -> u32 {
        u32::try_from(self.submitted_references.len()).unwrap_or(u32::MAX)
    }

    /// Returns the newest generation the app has submitted and not yet seen return.
    #[must_use]
    pub fn outstanding_reference_generation(&self) -> Option<u32> {
        self.submitted_references
            .iter()
            .map(|submitted| submitted.generation)
            .max()
    }

    /// Returns the second-warp policy selected after its labelled warm-up.
    #[must_use]
    pub const fn frame_policy(&self) -> FramePolicy {
        self.frame_policy.policy()
    }

    /// Returns the latest warp source identity.
    #[must_use]
    pub const fn last_warp_source(&self) -> Option<u64> {
        self.last_warp_source
    }

    /// Returns the scene the image now on the canvas was warped from.
    ///
    /// The submitted warp source says what is being drawn; this says what is being looked at, and
    /// the two differ for exactly one present after every completed scene.
    #[must_use]
    pub const fn presented_scene_id(&self) -> Option<u64> {
        self.presented_scene_id
    }

    /// Returns the bounded per-edit timing records in oldest-to-newest order.
    #[must_use]
    pub const fn level_timings(&self) -> &LevelTimingLedger {
        &self.level_timings
    }

    /// Returns the latest post-fence presented zoom, when known.
    #[must_use]
    pub fn last_presented_zoom_log2(&self) -> Option<f64> {
        let entry = self.present_facts_ref().presentation_ledger.iter().last()?;
        self.presented_scene_id?;
        if entry.warp_kind == ember_julibrot_present::WarpKind::HoldStale {
            entry.details.source_zoom_log2
        } else {
            Some(entry.details.requested_zoom_log2)
        }
    }

    /// Returns the zoom captured by the currently accepted reference orbit.
    #[must_use]
    pub const fn accepted_reference_zoom_log2(&self) -> Option<f64> {
        self.accepted_reference_zoom_log2
    }

    /// Returns the live capacity-selected progressive plan.
    #[must_use]
    pub const fn plan(&self) -> RefinementPlan {
        self.plan
    }

    /// Returns the applied backdrop scale and its capacity-selected Final extent.
    #[must_use]
    pub fn backdrop_facts(&self, viewer: &ViewerController) -> Option<(f64, [u32; 2])> {
        let backdrop = self.backdrop.as_ref()?;
        let current_stamp = self.view_stamp(viewer);
        let map = self.active_backdrop_map.or_else(|| {
            backdrop
                .ready
                .filter(|ready| ready.stamp.render_equivalent(current_stamp))
                .map(|ready| ready.map)
        })?;
        let PoseMap::Mapped(map) = map else {
            return None;
        };
        let final_spec = backdrop.plan.level(RefinementLevel::Final);
        Some((
            map.apron_scale,
            [final_spec.extent.width, final_spec.extent.height],
        ))
    }

    /// Returns the share of current grid centres beyond the neutral-height horizon.
    #[must_use]
    pub const fn horizon_fraction(&self) -> f64 {
        self.horizon_fraction
    }

    /// Returns the number of current grid centres beyond the neutral-height horizon.
    #[must_use]
    pub const fn horizon_pixels(&self) -> u64 {
        self.horizon_pixels
    }

    /// Returns the share of mapped centres whose f32 position is uncertified.
    #[must_use]
    pub const fn uncertain_fraction(&self) -> f64 {
        self.uncertain_fraction
    }

    /// Returns the number of mapped centres whose f32 position is uncertified.
    #[must_use]
    pub const fn uncertain_pixels(&self) -> u64 {
        self.uncertain_pixels
    }

    /// Reports the physical edge-on all-sky state.
    #[must_use]
    pub const fn edge_on(&self) -> bool {
        self.edge_on
    }

    /// Returns the infinity-norm condition number of the current screen map.
    #[must_use]
    pub const fn map_condition_number(&self) -> f64 {
        self.map_condition_number
    }
}
