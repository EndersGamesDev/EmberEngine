use ember_julibrot_math::PrecisionMode;

use super::ledger::{LatticeRefusal, presentation_ledger_entry, redraw_source_covers_destination};
use super::shade::{encode_shade, ensure_value_target, write_palette};
use super::{
    FENCE_BYTES, GpuState, HOT_HOMOGRAPHY_BYTE_OFFSET, HOT_SOURCE_VALID_BYTE_OFFSET, Presenter,
    SCENE_GRID_BYTE_OFFSET, apply_hold_policy, arm_fence, clear_warp_plan, encode_relief_redraw,
    enforce_lattice, pose_is_finite, warp_exposed_fraction,
};
use crate::fence::FenceLedger;
use crate::{
    FrameReceipt, FrameState, HotSlot, HotUniform, PaletteId, PaletteRecord, Pose, PoseMap,
    PresentError, PresentHot, PresentMain, PresentStatus, RefinementLevel, SubmissionKind, Warp,
    WarpKind, camera_rotation, camera_rotation_pairs, camera_translation, identity_warp_rows,
    pack_homography_rows, palette, view_scale, warp_shader,
};

/// Keeps the displayed redraw accepted while a render temporarily leases its record span.
pub(super) const fn retain_relief_plan_during_scene(
    planned_kind: WarpKind,
    records_ready: bool,
    scene_in_flight: bool,
    presented_kind: Option<WarpKind>,
) -> bool {
    matches!(planned_kind, WarpKind::ReliefRedraw)
        && !records_ready
        && scene_in_flight
        && matches!(presented_kind, Some(WarpKind::ReliefRedraw))
}

impl Presenter {
    /// Reports whether the retained completed picture is the requested Final.
    ///
    /// Publication epochs and orbit generations do not change rendered pixels, so this compares
    /// the render inputs plus the value contract instead of using whole-`Pose` equality.
    #[must_use]
    pub fn has_completed_requested_final(
        &self,
        requested: &Pose,
        iteration_cap: u32,
        precision_mode: PrecisionMode,
    ) -> bool {
        self.ledger.retained().is_some_and(|frame| {
            frame.level == RefinementLevel::Final
                && frame.iteration_cap == iteration_cap
                && frame.precision_mode == precision_mode.as_str()
                && crate::renders_same_picture(&frame.pose, requested)
        })
    }

    /// Writes exactly one 288-byte HOT payload into the checked three-slot ring.
    ///
    /// `hold_refused_warp` authorizes a covering retained source. The presenter independently
    /// proves that coverage before a refused or unavailable redraw may become a `HoldStale` plan,
    /// whose rows carry the held picture from its delivered extent to the destination lattice.
    #[allow(
        clippy::too_many_lines,
        reason = "HOT publication keeps pose, source identity, and exposure in one transaction"
    )]
    #[allow(
        clippy::cast_precision_loss,
        reason = "the destination lattice aspect is narrowed once into the binary32 GPU ABI"
    )]
    pub fn write_hot(&mut self, slot: HotSlot, hot: PresentHot, hold_refused_warp: bool) {
        let screen_rows = match hot.map {
            PoseMap::Mapped(map) => pack_homography_rows(map.rows),
            PoseMap::EdgeOn => Some(identity_warp_rows()),
        };
        let pose = self.main.as_ref().and_then(|main| {
            let pose = Pose {
                epoch: hot.epoch,
                orbit_generation: main.state.generation_applied,
                plane: hot.plane,
                object: hot.object,
                plane_origin: main.state.plane_origin_f64,
                zoom_log2: hot.state.zoom_log2,
                view: hot.view,
                grid_width: main.grid.width,
                grid_height: main.grid.height,
                map: hot.map,
                centre_from_reference_px: hot.state.centre_from_reference_px,
            };
            pose_is_finite(&pose).then_some(pose)
        });
        let plan = pose.as_ref().map_or_else(
            || clear_warp_plan(false, true),
            |to_pose| {
                if matches!(to_pose.map, PoseMap::EdgeOn) {
                    clear_warp_plan(true, false)
                } else if let (Some(frame), Some(_)) = (
                    self.ledger.retained(),
                    self.main.as_ref().and_then(PresentMain::precision_mode),
                ) {
                    Warp::reproject(frame, &frame.pose, to_pose)
                } else {
                    clear_warp_plan(false, true)
                }
            },
        );
        let hold_refused_warp = hold_refused_warp
            && self
                .ledger
                .retained()
                .zip(pose.as_ref())
                .is_some_and(|(source, requested)| {
                    redraw_source_covers_destination(&plan, source, requested)
                });
        let relief_records_ready = self.ledger.retained().is_some_and(|source| {
            plan.destination_pose.is_some_and(|destination| {
                self.retained_records_support_relief_redraw(source, &destination)
            })
        });
        let presented_kind = self
            .facts
            .presentation_ledger
            .iter()
            .last()
            .map(|entry| entry.warp_kind);
        let retain_visible_relief = retain_relief_plan_during_scene(
            plan.kind,
            relief_records_ready,
            self.facts.in_flight_scene_id.is_some(),
            presented_kind,
        );
        let mut attempt = crate::PlacementAttempt {
            refusal: plan.refusal_reason,
            max_error_px: plan.approx_max_error_px,
            p95_error_px: plan.approx_p95_error_px,
            ..crate::PlacementAttempt::default()
        };
        let plan = if plan.kind == WarpKind::ReliefRedraw
            && !relief_records_ready
            && !retain_visible_relief
        {
            attempt.fallback = Some("relief records unavailable");
            clear_warp_plan(plan.edge_on, true)
        } else {
            plan
        };
        let hold_source = self
            .ledger
            .retained()
            .or_else(|| self.ledger.held().map(|held| &held.frame));
        // The lattice the plan rows are expressed against: the pose this HOT payload publishes,
        // whose grid is the current MAIN grid. A hold from a picture drawn at another extent is
        // scaled onto this lattice rather than laid on it pixel for pixel.
        let warp_destination_extent = destination_extent(pose.as_ref(), self.main.as_ref());
        let plan = apply_hold_policy(
            plan,
            hold_source,
            hold_refused_warp,
            warp_destination_extent,
        );
        // Every plan that samples a source states the two lattices it maps between, and a plan
        // whose destination corners leave that source is refused here rather than presented at a
        // scale the geometry does not have.
        let attempted_lattice = plan.lattice;
        let (plan, lattice_refusal) = enforce_lattice(&plan, warp_destination_extent);
        // A refused control falls back to the neutral row rather than to a stale one, so a
        // non-finite value shows the flat chart instead of the last thing that happened to be
        // in the lane.
        let ambient = camera_rotation_pairs(hot.view.camera).unwrap_or([[1.0, 0.0, 1.0, 0.0]; 5]);
        let translation = camera_translation(hot.view.camera_translation).unwrap_or([[0.0; 4]; 2]);
        let observer = camera_rotation(hot.view.camera_yaw, hot.view.camera_pitch)
            .unwrap_or([1.0, 0.0, 1.0, 0.0]);
        let mut scale = view_scale(
            hot.view.height_scale,
            hot.view.distance_five,
            hot.view.distance_four,
        )
        .unwrap_or([0.0, 8.0, 8.0, 0.0]);
        if warp_destination_extent[1] > 0 {
            scale[3] = warp_destination_extent[0] as f32 / warp_destination_extent[1] as f32;
        }
        let screen_rows = screen_rows.unwrap_or_else(identity_warp_rows);
        let epoch = hot.epoch.to_le_bytes();
        let epoch_low = u32::from_le_bytes([epoch[0], epoch[1], epoch[2], epoch[3]]);
        let epoch_high = u32::from_le_bytes([epoch[4], epoch[5], epoch[6], epoch[7]]);
        let uniform = HotUniform {
            camera_rotation_pairs_0: ambient[0],
            camera_rotation_pairs_1: ambient[1],
            camera_rotation_pairs_2: ambient[2],
            camera_rotation_pairs_3: ambient[3],
            camera_rotation_pairs_4: ambient[4],
            camera_translation_0: translation[0],
            camera_translation_1: translation[1],
            observer_rotation: observer,
            view_scale: scale,
            homography_row_0: plan.rows[0],
            homography_row_1: plan.rows[1],
            homography_row_2: plan.rows[2],
            screen_to_plane_row_0: screen_rows[0],
            screen_to_plane_row_1: screen_rows[1],
            screen_to_plane_row_2: screen_rows[2],
            reserved_0: [0.0; 4],
            reserved_1: [0.0; 4],
            flags: [
                epoch_low,
                epoch_high,
                u32::from(plan.source_valid),
                u32::from(plan.edge_on),
            ],
        };
        let offset = u64::from(slot.dynamic_offset());
        self.queue
            .write_buffer(&self.gpu.hot_buffer, offset, bytemuck::bytes_of(&uniform));
        self.hot[slot.index() as usize] = pose;
        self.latest_hot_slot = Some(slot);
        self.hot_warp_source[slot.index() as usize].write_hot(&plan, hold_refused_warp);
        self.hot_warp_plan[slot.index() as usize] = Some(plan);
        // A refusal against the pose the retained scene was rendered at is not a disocclusion.
        // Exposure means the destination shows ground the source cannot cover, and the answer to
        // it is a completed scene; when the source already is the completed scene at this exact
        // pose there is no such ground, and restarting the ladder can only produce the same scene
        // again. Latching it there is how a held pose spends forever refining what it already has.
        let showing_retained_pose = pose.as_ref().is_some_and(|current| {
            self.ledger
                .retained()
                .is_some_and(|frame| crate::renders_same_picture(&frame.pose, current))
        });
        let exposed = plan.exposed && !showing_retained_pose;
        self.hot_exposed[slot.index() as usize] = exposed;
        self.exposure.observe_warp(exposed);
        self.facts.centre_from_reference_px = hot.state.centre_from_reference_px;
        self.facts.view = hot.view;
        let exposed_fraction = planned_exposed_fraction(
            &plan,
            pose.as_ref(),
            self.ledger
                .retained()
                .or_else(|| self.ledger.held().map(|held| &held.frame)),
        );
        attempt.exposure = exposed_fraction;
        attempt.lattice_refusal = lattice_refusal.map(LatticeRefusal::as_str);
        attempt.rejected_lattice = lattice_refusal.and(attempted_lattice);
        self.hot_attempt[slot.index() as usize] = attempt;
        self.facts.record_warp_plan(&plan, exposed_fraction);
        self.facts.destination_width = warp_destination_extent[0];
        self.facts.destination_height = warp_destination_extent[1];
        self.facts.warp_lattice_refusal = lattice_refusal.map(LatticeRefusal::as_str);
        self.facts.warp_exposed = exposed;
        self.facts.scene_fill_due = self.exposure.due();
        if matches!(plan.kind, WarpKind::ClearOnly | WarpKind::ReliefRedraw)
            && self.ledger.retained().is_none()
        {
            self.facts.status = PresentStatus::WaitingForFirstScene;
        } else if showing_retained_pose {
            self.facts.status = PresentStatus::ShowingCompletedScene;
        } else if plan.source_valid {
            self.facts.status = PresentStatus::ShowingStaleApproximation;
        }
    }

    /// Returns the level and exposure state of the accepted retained warp source.
    #[must_use]
    pub fn accepted_warp_source(&self, slot: HotSlot) -> Option<(RefinementLevel, bool)> {
        self.hot_warp_source[slot.index() as usize]
            .accepted_frame(self.ledger.retained(), self.ledger.held())
            .map(|frame| (frame.level, self.hot_exposed[slot.index() as usize]))
    }

    /// Reports whether this HOT slot selects a retained-record relief redraw.
    #[must_use]
    pub fn accepted_relief_redraw(&self, slot: HotSlot) -> bool {
        self.hot_warp_source[slot.index() as usize]
            .relief_frame(self.ledger.retained(), self.ledger.held())
            .is_some()
    }
    /// Submits value reprojection and the sole shade pass, then returns before completion.
    ///
    /// # Errors
    ///
    /// Returns a typed refusal for zero surface extent, unwritten HOT state, or a pending warp.
    pub fn frame(
        &mut self,
        state: FrameState<'_>,
        hot_slot: HotSlot,
    ) -> Result<FrameReceipt, PresentError> {
        let result = self.try_frame(state, hot_slot);
        if let Err(error) = &result {
            self.facts.status = PresentStatus::Refused(error.clone());
        }
        result
    }

    #[allow(
        clippy::too_many_lines,
        reason = "warp submission keeps its ordered GPU transaction together"
    )]
    fn try_frame(
        &mut self,
        state: FrameState<'_>,
        hot_slot: HotSlot,
    ) -> Result<FrameReceipt, PresentError> {
        if state.canvas_width == 0 || state.canvas_height == 0 {
            return Err(PresentError::SurfaceTargetZero);
        }
        if self.warp_fence.is_some() {
            return Err(PresentError::Device {
                operation: "submit warp while surface fence is pending",
            });
        }
        if self.hot[hot_slot.index() as usize].is_none() {
            return Err(PresentError::Device {
                operation: "select unwritten HOT slot",
            });
        }
        let precision_mode = self
            .main
            .as_ref()
            .and_then(PresentMain::precision_mode)
            .ok_or(PresentError::Device {
                operation: "decode precision policy",
            })?;
        let warp_id = self.next_warp_id;
        self.next_warp_id = warp_id.checked_add(1).ok_or(PresentError::Device {
            operation: "advance warp identity",
        })?;
        let warp_destination_extent = destination_extent(
            self.hot[hot_slot.index() as usize].as_ref(),
            self.main.as_ref(),
        );
        let mut attempt = self.hot_attempt[hot_slot.index() as usize];
        let source_slot = self.hot_warp_source[hot_slot.index() as usize];
        let mut presented_plan = self.hot_warp_plan[hot_slot.index() as usize]
            .unwrap_or_else(|| clear_warp_plan(false, true));
        let source = source_slot
            .frame(self.ledger.retained(), self.ledger.held())
            .cloned();
        let mut source_scene_id = source.as_ref().map(|frame| frame.scene_id);
        let mut texture_index = source
            .as_ref()
            .map_or(0, |frame| frame.texture_index as usize);
        let planned_relief_redraw = source_slot
            .relief_frame(self.ledger.retained(), self.ledger.held())
            .is_some();
        if source.is_none() {
            if presented_plan.source_valid {
                attempt.fallback = Some("source retired");
            }
            self.clear_hot_source(hot_slot);
            presented_plan = clear_warp_plan(presented_plan.edge_on, true);
        }
        let selected = selected_or_classic(self.main.as_ref());
        ensure_value_target(
            &self.device,
            &mut self.gpu,
            [state.canvas_width, state.canvas_height],
        );
        write_palette(&self.queue, &self.gpu, selected.1);
        let relief_redraw_prepared = if planned_relief_redraw {
            let source = source.as_ref().ok_or(PresentError::Device {
                operation: "select relief redraw source",
            })?;
            let destination =
                presented_plan
                    .destination_pose
                    .as_ref()
                    .ok_or(PresentError::Device {
                        operation: "select relief redraw destination",
                    })?;
            self.prepare_relief_redraw(
                source,
                destination,
                [state.canvas_width, state.canvas_height],
            )?
        } else {
            false
        };
        let relief_redraw = relief_redraw_prepared;
        let mut held_stale = source_slot.held_stale;
        if planned_relief_redraw && !relief_redraw {
            let candidate = apply_hold_policy(
                clear_warp_plan(false, true),
                source.as_ref(),
                source_slot.hold_on_redraw_refusal,
                warp_destination_extent,
            );
            let (fallback, refusal) = enforce_lattice(&candidate, warp_destination_extent);
            attempt.fallback = Some("relief redraw unavailable");
            attempt.rejected_lattice = refusal.and(candidate.lattice);
            attempt.lattice_refusal = refusal.map(LatticeRefusal::as_str);
            attempt.exposure = None;
            self.hot_attempt[hot_slot.index() as usize] = attempt;
            self.facts.warp_lattice_refusal = refusal.map(LatticeRefusal::as_str);
            self.rewrite_hot_warp(hot_slot, &fallback);
            self.hot_exposed[hot_slot.index() as usize] = fallback.exposed;
            self.facts.record_warp_plan(&fallback, None);
            presented_plan = fallback;
            held_stale = fallback.kind == WarpKind::HoldStale;
            if !fallback.source_valid {
                source_scene_id = None;
                texture_index = 0;
            }
        }
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Julibrot value reprojection, shade, and fence"),
            });
        if relief_redraw {
            encode_relief_redraw(
                &mut encoder,
                &self.gpu,
                &self.gpu.presentation_values.view,
                hot_slot.dynamic_offset(),
            );
            self.facts.record_relief_redraw();
            self.facts
                .record_relief_coverage(presented_plan.predicted_exposed_fraction);
        } else {
            self.write_warp_destination_extent(warp_destination_extent);
            encode_image_warp(
                &mut encoder,
                &self.gpu,
                &self.gpu.presentation_values.view,
                texture_index,
                hot_slot.dynamic_offset(),
            );
            if held_stale {
                self.facts.record_warp_hold();
            }
        }
        encode_shade(&mut encoder, &self.gpu, state.surface_view);
        // An armed copy is drawn here or not at all. The second encode is the same call the
        // presentation just made, appended to the same encoder before it is submitted, so nothing
        // — a scene promotion, a control move, a uniform write — can land between the two draws:
        // there is no turn of the loop between them to land in. A capture that cannot be encoded
        // refuses with its reason and leaves the frame alone; the picture is not a casualty of a
        // measurement of it.
        let armed_capture = if self.frame_readback_armed {
            let extent = [state.canvas_width, state.canvas_height];
            match self.encode_offscreen_capture(&mut encoder, extent, warp_id, source_scene_id) {
                Ok(copy) => Some(copy),
                Err(error) => {
                    self.disarm_offscreen_frame_readback();
                    self.frame_readback_refusal = Some(error);
                    None
                }
            }
        } else {
            None
        };
        encoder.clear_buffer(&self.gpu.warp_fence, 0, Some(FENCE_BYTES));
        self.queue.submit([encoder.finish()]);
        let requested = self.hot[hot_slot.index() as usize]
            .as_ref()
            .expect("try_frame already checked that the HOT slot was written");
        let effective = source.as_ref().filter(|_| source_scene_id.is_some());
        let mut entry = presentation_ledger_entry(
            &presented_plan,
            requested,
            effective,
            [state.canvas_width, state.canvas_height],
        );
        entry.details.warp_id = warp_id;
        entry.details.refresh_id = state.refresh_id;
        entry.details.palette_id = selected.0 as u32;
        entry.details.warp_policy = precision_mode.as_str();
        entry.details.destination_extent = warp_destination_extent;
        entry.details.attempt = attempt;
        entry.details.held_since_scene_id = self
            .ledger
            .held()
            .filter(|held| Some(held.frame.scene_id) == source_scene_id)
            .map(|held| held.held_since_scene_id);
        self.pending_presentation = Some((warp_id, entry));
        let offscreen_copy = armed_capture.is_some();
        // The map may only be asked for once the commands carrying the copy have been submitted.
        if let Some(copy) = armed_capture {
            self.retain_encoded_readback(copy);
        }
        self.warp_fence = Some(arm_fence(
            &self.gpu.warp_fence,
            None,
            FenceLedger::new(
                SubmissionKind::Warp,
                warp_id,
                source_scene_id,
                precision_mode.as_str(),
                self.warp_samples.next(),
                state.now_ms,
                self.config.fence_deadline_ms,
                self.config.max_fence_polls,
            ),
        ));
        if source_scene_id.is_none() {
            self.facts.refreshes_without_scene =
                self.facts.refreshes_without_scene.saturating_add(1);
        }
        Ok(FrameReceipt {
            offscreen_copy,
            refresh_id: state.refresh_id,
            warp_id,
            source_scene_id,
            precision_mode: precision_mode.as_str(),
            exposed: self.hot_exposed[hot_slot.index() as usize],
            status: self.facts.status.clone(),
        })
    }

    /// Commit the matching draw with app revision and monotonic observation times.
    pub fn record_presented_observation(
        &mut self,
        warp_id: u64,
        revision: Option<u64>,
        present_us: Option<u64>,
        stale_since_us: Option<u64>,
    ) {
        let Some((pending_id, mut entry)) = self.pending_presentation else {
            return;
        };
        if pending_id == warp_id {
            self.pending_presentation = None;
            entry.details.request_revision = revision;
            entry.details.present_us = present_us;
            entry.details.stale_since_us = stale_since_us;
            self.facts.presentation_ledger.record(&entry);
        }
    }

    /// Inspect only the staged draw for the completed warp.
    #[must_use]
    pub fn pending_draw(&self, warp_id: u64) -> Option<&crate::PresentationLedgerEntry> {
        self.pending_presentation
            .as_ref()
            .filter(|(id, _)| *id == warp_id)
            .map(|(_, entry)| entry)
    }

    /// Retire a dropped draw without changing the last presentation.
    pub fn discard_presentation(&mut self, warp_id: u64) {
        if self.pending_draw(warp_id).is_some() {
            self.pending_presentation = None;
        }
    }

    /// Publishes the destination lattice the plan rows were built against to the warp fragment.
    ///
    /// The fragment builds its destination point from the chart and `scene.grid.xy`
    /// (`warp_shader.rs` line 20), and that buffer is last written by a scene submission or by a
    /// relief redraw, either of which can name a different extent than the pose this warp is
    /// planned against: a refinement-level change between the last completed scene and the
    /// current grid, or a redraw that names the retained records' extent. Writing the pose's own
    /// grid immediately before the warp submission keeps the fragment's destination lattice the
    /// one the rows assume. Both writers restate the whole uniform before their own pass, so this
    /// cannot reach a scene pass.
    fn write_warp_destination_extent(&self, extent: [u32; 2]) {
        self.queue.write_buffer(
            &self.gpu.scene_buffers[0],
            SCENE_GRID_BYTE_OFFSET,
            bytemuck::bytes_of(&extent),
        );
    }

    fn clear_hot_source(&self, hot_slot: HotSlot) {
        self.queue.write_buffer(
            &self.gpu.hot_buffer,
            u64::from(hot_slot.dynamic_offset()) + HOT_SOURCE_VALID_BYTE_OFFSET,
            bytemuck::bytes_of(&0_u32),
        );
    }

    fn rewrite_hot_warp(&self, hot_slot: HotSlot, plan: &crate::WarpPlan) {
        let offset = u64::from(hot_slot.dynamic_offset());
        self.queue.write_buffer(
            &self.gpu.hot_buffer,
            offset + HOT_HOMOGRAPHY_BYTE_OFFSET,
            bytemuck::bytes_of(&plan.rows),
        );
        self.queue.write_buffer(
            &self.gpu.hot_buffer,
            offset + HOT_SOURCE_VALID_BYTE_OFFSET,
            bytemuck::bytes_of(&u32::from(plan.source_valid)),
        );
    }
}

/// The destination pixel lattice a plan is expressed against: the pose's grid, else MAIN's.
pub(super) fn destination_extent(pose: Option<&Pose>, main: Option<&PresentMain>) -> [u32; 2] {
    pose.map_or_else(
        || main.map_or([0, 0], |main| [main.grid.width, main.grid.height]),
        |pose| [pose.grid_width, pose.grid_height],
    )
}

pub(super) fn planned_exposed_fraction(
    plan: &crate::WarpPlan,
    to_pose: Option<&Pose>,
    source: Option<&crate::SceneFrame>,
) -> Option<f64> {
    if plan.kind == WarpKind::ReliefRedraw {
        return plan.predicted_exposed_fraction;
    }
    to_pose.and_then(|to_pose| warp_exposed_fraction(plan, to_pose, source))
}

pub(super) fn create_warp_pipeline(
    device: &wgpu::Device,
    surface_format: wgpu::TextureFormat,
    texture_layout: &wgpu::BindGroupLayout,
    hot_layout: &wgpu::BindGroupLayout,
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Julibrot sole warp shader"),
        source: wgpu::ShaderSource::Wgsl(warp_shader().into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Julibrot sole warp pipeline"),
        bind_group_layouts: &[texture_layout, hot_layout],
        push_constant_ranges: &[],
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Julibrot sole warp pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("warp_vertex"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("warp_fragment"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    })
}

pub(super) fn encode_image_warp(
    encoder: &mut wgpu::CommandEncoder,
    gpu: &GpuState,
    surface_view: &wgpu::TextureView,
    texture_index: usize,
    hot_offset: u32,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Julibrot sole warp pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: surface_view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(warp_load_color()),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        occlusion_query_set: None,
        timestamp_writes: None,
    });
    pass.set_pipeline(&gpu.warp_pipeline);
    pass.set_bind_group(0, &gpu.scene_textures[texture_index].warp_group, &[]);
    pass.set_bind_group(1, &gpu.warp_hot_group, &[hot_offset]);
    pass.draw(0..3, 0..1);
}

pub(super) const fn warp_load_color() -> wgpu::Color {
    wgpu::Color {
        r: 0.0,
        g: 0.0,
        b: 4.0,
        a: 1.0,
    }
}

pub(super) fn selected_or_classic(main: Option<&PresentMain>) -> (PaletteId, PaletteRecord) {
    main.and_then(PresentMain::selected_palette)
        .unwrap_or((PaletteId::Classic, palette(PaletteId::Classic)))
}
