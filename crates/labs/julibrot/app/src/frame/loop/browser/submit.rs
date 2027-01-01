use super::*;

impl BrowserFrameLoop {
    pub(super) fn prepare_due_level(&mut self) -> bool {
        if self.active_backdrop_map.is_some() {
            return false;
        }
        let Some(level) = self.loop_state.due() else {
            return false;
        };
        if self.prepared_level == Some(level) {
            return false;
        }
        if self.grid_round != self.loop_state.ladder_round() {
            let Some(grids) = self.main_grid_pair.as_mut() else {
                return false;
            };
            std::mem::swap(&mut grids.current, &mut grids.spare);
            self.grid_round = self.loop_state.ladder_round();
        }
        self.prepared_level = Some(level);
        level == RefinementLevel::Final
    }

    fn ready_backdrop(&self, viewer: &ViewerController) -> Option<BackdropReady> {
        let current = self.view_stamp(viewer);
        self.backdrop.as_ref()?.ready.filter(|ready| {
            ready.stamp.render_equivalent(current) && self.active_backdrop_map.is_none()
        })
    }

    pub(super) fn scene_sample(
        &self,
        facts: DispatchFacts,
        zoom_log2: f64,
    ) -> ember_julibrot_present::SceneSample {
        let reference = self.current_orbit.and_then(|handle| {
            let orbit = self.orbits.get(handle).ok()?;
            let receipt = self.accepted_reference_receipt.as_ref()?;
            let lease = receipt.lease;
            if receipt.handle != handle
                || lease.main_generation != self.main.generation_applied
                || lease.centre_revision != self.main.centre_revision
                || lease.precision_mode != self.main.precision_mode
                || lease.precision_bits != orbit.precision_bits
                || lease.orbit_length != orbit.length
                || facts.orbit_generation != Some(handle.generation)
                || facts.mode != KernelMode::Perturbation
                || orbit.precision_mode != facts.precision_mode
                || orbit.length != facts.orbit_length
            {
                return None;
            }
            let accepted = super::super::accepted_reference_facts(
                receipt.verification,
                receipt.max_consumed_word_error_ulps,
                receipt.precision_escalations,
            );
            Some(ember_julibrot_present::ReferenceSample {
                precision_bits: orbit.precision_bits,
                verification: accepted.reference_verification,
                consumed_word_error_ulps: accepted.consumed_word_error_ulps,
                precision_escalations: accepted.precision_escalations,
            })
        });
        ember_julibrot_present::SceneSample {
            generation: self.main.generation_applied,
            centre_revision: self.main.centre_revision,
            zoom_log2,
            mode: facts.mode,
            level: facts.level,
            extent: [facts.delivered_extent.width, facts.delivered_extent.height],
            precision_mode: facts.precision_mode,
            sampled_cap: facts.delivered_max_iter,
            scene_cap: self.main.delivered_iter_cap,
            orbit_generation: facts.orbit_generation,
            orbit_length: facts.orbit_generation.map(|_| facts.orbit_length),
            bound_length: facts
                .orbit_generation
                .map(|_| facts.orbit_length.min(facts.delivered_max_iter)),
            reference,
        }
    }

    pub(super) fn install_main(
        &mut self,
        viewer: &ViewerController,
        object: ObjectAngles,
        plane: Plane,
        map: PoseMap,
    ) {
        let ready_backdrop = self.ready_backdrop(viewer);
        let (grid, source_map, requested_width, delivered_iter_cap, backdrop) =
            if let Some(source_map) = self.active_backdrop_map {
                let backdrop = self
                    .backdrop
                    .as_ref()
                    .expect("active backdrop map always owns a grid");
                let mut grid = backdrop.grid.clone();
                let final_spec = backdrop.plan.level(RefinementLevel::Final);
                grid.width = final_spec.extent.width;
                grid.height = final_spec.extent.height;
                grid.level = super::BACKDROP_PRESENT_LEVEL;
                (
                    grid,
                    source_map,
                    backdrop.plan.requested_extent.width,
                    super::published_iteration_cap(&backdrop.plan),
                    None,
                )
            } else {
                let mut grid = self
                    .main_grid_pair
                    .as_ref()
                    .unwrap_or_else(|| {
                        unreachable!("main grid pair is present outside replacement")
                    })
                    .current
                    .clone();
                if let Some(level) = self.prepared_level {
                    let spec = self.plan.level(level);
                    grid.width = spec.extent.width;
                    grid.height = spec.extent.height;
                    grid.level = level;
                }
                let backdrop = ready_backdrop.map(|ready| {
                    let stored = self
                        .backdrop
                        .as_ref()
                        .expect("ready backdrop always owns a grid");
                    PresentBackdrop {
                        grid: stored.grid.clone(),
                        iteration_cap: super::published_iteration_cap(&stored.plan),
                        plane,
                        map: ready.map,
                    }
                });
                (
                    grid,
                    map,
                    self.plan.requested_extent.width,
                    super::published_iteration_cap(&self.plan),
                    backdrop,
                )
            };
        self.main.delivered_iter_cap = delivered_iter_cap;
        let facts_pose = (map, [grid.width, grid.height]);
        if self.facts_pose != facts_pose {
            let horizon = super::horizon_facts(map, facts_pose.1);
            self.horizon_pixels = horizon.pixels;
            self.horizon_fraction = horizon.fraction;
            self.uncertain_pixels = horizon.uncertain_pixels;
            self.uncertain_fraction = horizon.uncertain_fraction;
            self.map_condition_number = horizon.condition_number;
            self.edge_on = horizon.edge_on;
            self.facts_pose = facts_pose;
        }
        self.presenter.set_main(PresentMain {
            epoch: self.owner_epoch,
            state: super::main_for_grid(self.main, grid.width, requested_width),
            grid,
            object,
            plane,
            map: source_map,
            backdrop,
        });
    }

    pub(super) fn observe_scene_selection(&mut self, viewer: &ViewerController) {
        let selection = SceneSelection {
            generation: self.main.generation_applied,
            requested_iter_cap: self.main.requested_iter_cap,
            plane_origin_f64: self.main.plane_origin_f64,
            precision_mode: self.main.precision_mode,
        };
        if self.scene_ready(viewer.requested().zoom_log2)
            && self.submitted_references.is_empty()
            && viewer.navigation_pending_depth() == 0
            && self
                .scene_selection
                .is_some_and(|previous| previous != selection)
        {
            self.loop_state
                .scene_selection_changed(self.main.generation_applied);
            self.prepared_level = None;
        }
        self.scene_selection = Some(selection);
    }

    /// Stamps the view the next presented image is expected to reproduce.
    pub(super) fn view_stamp(&self, viewer: &ViewerController) -> ViewStamp {
        let requested = viewer.requested();
        ViewStamp {
            generation_applied: self.main.generation_applied,
            centre_revision: self.main.centre_revision,
            requested_iter_cap: self.main.requested_iter_cap,
            plane_origin_f64: self.main.plane_origin_f64,
            view: requested.view,
            zoom_log2: requested.zoom_log2,
            object_angles: requested.object_angles,
            map: super::stamped_screen_map(viewer, &self.plan),
            precision_mode: self.main.precision_mode,
        }
    }

    /// Reports whether the image on the canvas belongs to an older requested view.
    ///
    /// Nothing has been presented before the first warp completes, so an unstarted page reads
    /// stale, which is the honest answer: it is showing no view at all.
    #[must_use]
    pub fn presented_view_is_stale(&self, viewer: &ViewerController) -> bool {
        let current = self.view_stamp(viewer);
        self.presented_view
            .is_none_or(|presented| !presented.render_equivalent(current))
    }

    pub(super) fn prepared_extent(&self) -> [u32; 2] {
        if self.active_backdrop_map.is_some()
            && let Some(backdrop) = &self.backdrop
        {
            let final_spec = backdrop.plan.level(RefinementLevel::Final);
            return [final_spec.extent.width, final_spec.extent.height];
        }
        self.prepared_level.map_or_else(
            || {
                let grid = &self
                    .main_grid_pair
                    .as_ref()
                    .unwrap_or_else(|| {
                        unreachable!("main grid pair is present outside replacement")
                    })
                    .current;
                [grid.width, grid.height]
            },
            |level| {
                let extent = self.plan.level(level).extent;
                [extent.width, extent.height]
            },
        )
    }

    pub(super) fn rebuild_grid_if_needed(
        &mut self,
        requested_max_iter: u32,
    ) -> Result<(), AppError> {
        if self.plan.requested_max_iter == requested_max_iter {
            return Ok(());
        }
        self.release_backdrop()?;
        let old_plan = self.plan;
        let requested_extent = self.plan.requested_extent;
        self.retire_main_grid_pair()?;
        let next = match self.kernel_submission.plan(
            &self.executor,
            KernelPlan {
                target: KernelGridTarget::Main,
                requested_extent,
                requested_max_iter,
                precision_mode: Some(self.precision_mode),
            },
        ) {
            Ok(planning) => planning.into_plan(),
            Err(error) => {
                self.restore_main_grid_pair(&old_plan)?;
                return Err(kernel_error(error));
            }
        };
        let [grid, spare] = match self.kernel_submission.allocate_grid_pair(
            &mut self.executor,
            KernelGridTarget::Main,
            &next,
            None,
        ) {
            Ok(allocation) => allocation.into_grids(),
            Err(error) => {
                self.restore_main_grid_pair(&old_plan)?;
                return Err(kernel_error(error));
            }
        };
        self.main_grid_pair = Some(MainGridPair {
            current: grid,
            spare,
        });
        self.plan = next;
        self.grid_round = self.loop_state.ladder_round();
        Ok(())
    }

    pub(super) fn synchronize_precision_mode(
        &mut self,
        viewer: &mut ViewerController,
    ) -> Result<(), AppError> {
        let next = viewer.requested().precision_mode;
        if next == self.precision_mode {
            return Ok(());
        }
        self.release_backdrop()?;
        let old_plan = self.plan;
        self.retire_main_grid_pair()?;
        let next_plan = match self.kernel_submission.plan(
            &self.executor,
            KernelPlan {
                target: KernelGridTarget::Main,
                requested_extent: old_plan.requested_extent,
                requested_max_iter: old_plan.requested_max_iter,
                precision_mode: Some(next),
            },
        ) {
            Ok(planning) => planning.into_plan(),
            Err(error) => {
                self.restore_main_grid_pair(&old_plan)?;
                return Err(kernel_error(error));
            }
        };
        let [next_grid, next_spare] = match self.kernel_submission.allocate_grid_pair(
            &mut self.executor,
            KernelGridTarget::Main,
            &next_plan,
            None,
        ) {
            Ok(allocation) => allocation.into_grids(),
            Err(error) => {
                self.restore_main_grid_pair(&old_plan)?;
                return Err(kernel_error(error));
            }
        };
        if let Err(error) = super::super::apply_precision_mode(
            next,
            &mut self.precision_mode,
            &mut self.loop_state,
            &mut self.plan,
            viewer,
        ) {
            self.free_grid(KernelGridTarget::Main, &next_grid)?;
            self.free_grid(KernelGridTarget::Main, &next_spare)?;
            self.restore_main_grid_pair(&old_plan)?;
            return Err(error);
        }
        self.plan = next_plan;
        self.main_grid_pair = Some(MainGridPair {
            current: next_grid,
            spare: next_spare,
        });
        self.grid_round = self.loop_state.ladder_round();
        self.prepared_level = None;
        self.scene_selection = None;
        Ok(())
    }

    fn retire_main_grid_pair(&mut self) -> Result<(), AppError> {
        let Some(MainGridPair { current, spare }) = self.main_grid_pair.take() else {
            return Err(AppError::Kernel(
                "main grid replacement has no alternate grid".to_string(),
            ));
        };
        if let Err(error) = self.free_grid(KernelGridTarget::Main, &spare) {
            self.main_grid_pair = Some(MainGridPair { current, spare });
            return Err(error);
        }
        if let Err(error) = self.free_grid(KernelGridTarget::Main, &current) {
            let spare = self
                .kernel_submission
                .allocate_grid(&mut self.executor, KernelGridTarget::Main, &self.plan)
                .map(AllocatedKernelGrid::into_grid)
                .map_err(kernel_error)?;
            self.main_grid_pair = Some(MainGridPair { current, spare });
            return Err(error);
        }
        Ok(())
    }

    fn restore_main_grid_pair(&mut self, plan: &RefinementPlan) -> Result<(), AppError> {
        let [grid, spare] = self
            .kernel_submission
            .allocate_grid_pair(&mut self.executor, KernelGridTarget::Main, plan, None)
            .map_err(kernel_error)?
            .into_grids();
        self.main_grid_pair = Some(MainGridPair {
            current: grid,
            spare,
        });
        self.plan = *plan;
        self.grid_round = self.loop_state.ladder_round();
        Ok(())
    }

    pub(super) fn free_grid(
        &mut self,
        target: KernelGridTarget,
        grid: &EscapeGrid,
    ) -> Result<(), AppError> {
        self.kernel_submission
            .retire(&mut self.executor, target, grid.clone())
            .map_err(kernel_error)?;
        self.presenter.forget_retained_grid(grid);
        Ok(())
    }

    pub(super) fn submit_due_scene(
        &mut self,
        viewer: &ViewerController,
        object: ObjectAngles,
        plane: Plane,
        map: PoseMap,
        centre_from_reference_px: [f64; 2],
        slot: HotSlot,
        owner_epoch: u64,
        now_ms: f64,
    ) -> Result<Option<u64>, AppError> {
        if matches!(map, PoseMap::Mapped(_))
            && (!self.submitted_references.is_empty() || viewer.navigation_pending_depth() != 0)
        {
            return Ok(None);
        }
        if !self.scene_ready(viewer.requested().zoom_log2) {
            return Ok(None);
        }
        if self.active_backdrop_map.is_some() {
            return self.submit_due_backdrop(viewer, plane, slot, owner_epoch, now_ms);
        }
        let Some(level) = self.loop_state.due() else {
            return Ok(None);
        };
        if self.prepared_level != Some(level) {
            return Ok(None);
        }
        let grid = &mut self
            .main_grid_pair
            .as_mut()
            .unwrap_or_else(|| unreachable!("main grid pair is present outside replacement"))
            .current;
        if matches!(map, PoseMap::EdgeOn) {
            super::stamp_scene_level(grid, &self.plan, level);
        }
        let facts = if let PoseMap::Mapped(screen_to_plane) = map {
            self.presenter.forget_retained_records(grid);
            let params = EscapeParams::new(viewer.requested().iteration_cap);
            let mode = KernelMode::for_zoom(viewer.requested().zoom_log2);
            let publication = match mode {
                KernelMode::Shallow => {
                    let centre = self
                        .shallow_centre
                        .as_ref()
                        .ok_or_else(|| AppError::Kernel("missing shallow centre".to_string()))?;
                    let split = split_centre(centre).map_err(math_error)?;
                    let scale = shallow_pixel_scale(
                        viewer.requested().zoom_log2,
                        self.plan.level(level).extent.width,
                    )
                    .map_err(math_error)?;
                    let job = KernelJob::WholeGrid(WholeGridJob {
                        target: KernelGridTarget::Main,
                        owner_epoch,
                        precision_mode: viewer.requested().precision_mode,
                        level,
                        requested_extent: self.plan.requested_extent,
                        plane,
                        screen_to_plane,
                        params,
                        mode: WholeGridMode::Shallow {
                            centre: split,
                            pixel_scale: scale,
                        },
                        paired_allocation: None,
                        source_reconstruction: None,
                    });
                    self.kernel_submission
                        .submit(
                            BrowserKernelDispatch {
                                executor: &self.executor,
                                device: &self.device,
                                queue: &self.queue,
                                reference_span: None,
                            },
                            std::slice::from_mut(grid),
                            &job,
                        )
                        .map_err(kernel_error)?
                }
                KernelMode::Perturbation => {
                    let handle = self
                        .current_orbit
                        .ok_or_else(|| AppError::Kernel("missing reference orbit".to_string()))?;
                    let orbit = self.orbits.get(handle).map_err(registry_error)?;
                    let scale = scale_split(
                        viewer.requested().zoom_log2,
                        self.plan.level(level).extent.width,
                    )
                    .map_err(math_error)?;
                    let reference = self.kernel_submission.reference_identity(
                        &orbit.span,
                        handle.generation,
                        orbit.length,
                        orbit.precision_bits,
                        orbit.precision_mode,
                    );
                    let job = KernelJob::WholeGrid(WholeGridJob {
                        target: KernelGridTarget::Main,
                        owner_epoch,
                        precision_mode: viewer.requested().precision_mode,
                        level,
                        requested_extent: self.plan.requested_extent,
                        plane,
                        screen_to_plane,
                        params,
                        mode: WholeGridMode::Perturbation {
                            centre_from_reference_px,
                            scale,
                            reference,
                        },
                        paired_allocation: None,
                        source_reconstruction: None,
                    });
                    self.kernel_submission
                        .submit(
                            BrowserKernelDispatch {
                                executor: &self.executor,
                                device: &self.device,
                                queue: &self.queue,
                                reference_span: Some(&orbit.span),
                            },
                            std::slice::from_mut(grid),
                            &job,
                        )
                        .map_err(kernel_error)?
                }
            };
            Some(publication.into_facts())
        } else {
            None
        };
        self.main.delivered_iter_cap = super::published_iteration_cap(&self.plan);
        self.install_main(viewer, object, plane, map);
        let samples = ember_julibrot_present::SceneSamples {
            main: facts.map(|facts| self.scene_sample(facts, viewer.requested().zoom_log2)),
            backdrop: self
                .ready_backdrop(viewer)
                .map(|ready| (ready.scene_id, ready.sample)),
        };
        match self.presenter.submit_sampled_scene(slot, now_ms, samples) {
            Ok(scene_id) => {
                let _paired_generation = self.kernel_submission.bind_paired_fence(scene_id);
                self.last_dispatch = facts;
                self.level_timings
                    .begin_scene(self.main.centre_revision, scene_id, level);
                self.loop_state.submitted(scene_id, level);
                Ok(Some(scene_id))
            }
            Err(ember_julibrot_present::PresentError::SceneBusy { .. }) => {
                let _abandoned = self.kernel_submission.abandon_unbound_pair();
                Ok(None)
            }
            Err(error) => {
                let _abandoned = self.kernel_submission.abandon_unbound_pair();
                Err(present_error(error))
            }
        }
    }
}
