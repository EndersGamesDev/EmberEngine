use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use ember_webgen::{Integer64Field, Integer64Representation, Manifest, RenderedBundle};
use serde_json::Value;
use sha2::{Digest, Sha256};

const TEMPLATE_HASH: &str = "6088874b67ab4aad1fa0bfec0c010affe7ca1b0d0c6657825b54ca895b188c77";

fn repository_path(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

fn bundle() -> RenderedBundle {
    let ids = ember_webgen::game_ids(&repository_path("web/games.json"))
        .expect("the production catalog is valid");
    ember_webgen::render("golden", &ids).expect("production templates render")
}

fn golden_name(path: &str) -> String {
    format!("{}.golden", path.replace('/', "__"))
}

fn has_golden(path: &str) -> bool {
    // Behaviour inputs and line maps use the exact source-plus-preamble and
    // adjacent-map assertions below instead of duplicated golden files.
    path.starts_with("schema/") || path.ends_with(".d.ts") || path == "ts/exhaustive-consumer.ts"
}

fn digest(bytes: &[u8]) -> String {
    let mut output = String::new();
    for byte in Sha256::digest(bytes) {
        write!(output, "{byte:02x}").expect("writing to a string cannot fail");
    }
    output
}

#[test]
fn every_production_template_is_deterministic() {
    let first = bundle();
    let second = bundle();
    assert_eq!(first, second);
    assert_eq!(first.template_source_hash, TEMPLATE_HASH);
    assert_eq!(ember_webgen::template_source_hash(), TEMPLATE_HASH);
}

#[test]
fn every_emitted_file_matches_its_golden_bytes() {
    let bundle = bundle();
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let actual_names = bundle
        .files
        .iter()
        .filter(|file| has_golden(&file.path))
        .map(|file| golden_name(&file.path))
        .collect::<BTreeSet<_>>();
    let expected_names = fs::read_dir(&directory)
        .expect("golden directory exists")
        .map(|entry| entry.expect("golden entry is readable").file_name())
        .filter_map(|name| name.into_string().ok())
        .filter(|name| name != "README.md")
        .collect::<BTreeSet<_>>();
    assert_eq!(actual_names, expected_names);
    for file in bundle
        .files
        .into_iter()
        .filter(|file| has_golden(&file.path))
    {
        let expected = fs::read(directory.join(golden_name(&file.path)))
            .expect("every rendered path has a golden file");
        assert_eq!(file.bytes, expected, "golden drift for {}", file.path);
    }
}

#[test]
fn every_emitted_file_has_exactly_one_final_newline() {
    let bundle = bundle();
    for file in &bundle.files {
        assert!(
            file.bytes.ends_with(b"\n"),
            "{} lacks a final newline",
            file.path
        );
        assert!(
            !file.bytes.ends_with(b"\n\n"),
            "{} ends with a blank line",
            file.path
        );
    }
    let temporary = tempfile::tempdir().expect("temporary directory is available");
    let out = temporary.path().join("target/web-generated/golden");
    ember_webgen::write(&out, &bundle).expect("bundle writes");
    let manifest = fs::read(out.join("manifest.json")).expect("manifest is readable");
    assert!(manifest.ends_with(b"\n"));
    assert!(!manifest.ends_with(b"\n\n"));
}

#[test]
fn every_union_count_is_pinned_to_its_descriptor() {
    let expected = vec![
        ("arena-core".into(), "SupplyKind".into(), 2),
        ("arena-core".into(), "C2S".into(), 7),
        ("arena-core".into(), "S2C".into(), 14),
        ("fire-core".into(), "Phase".into(), 4),
        ("fire-core".into(), "C2S".into(), 10),
        ("fire-core".into(), "S2C".into(), 10),
        ("kings-core".into(), "Kind".into(), 9),
        ("kings-core".into(), "Phase".into(), 3),
        ("kings-core".into(), "EndReason".into(), 5),
        ("kings-core".into(), "ActionKind".into(), 7),
        ("kings-core".into(), "C2S".into(), 9),
        ("kings-core".into(), "S2C".into(), 10),
        ("league-core".into(), "Phase".into(), 3),
        ("league-core".into(), "Cmd".into(), 8),
        ("league-core".into(), "C2S".into(), 9),
        ("league-core".into(), "S2C".into(), 11),
        ("ember-loader".into(), "Phase".into(), 7),
        ("ember-loader".into(), "Status".into(), 4),
        ("what-is-this".into(), "StageStatus".into(), 2),
        ("what-is-this".into(), "KernelStatus".into(), 2),
        ("ember-julibrot-app".into(), "TimingLevel".into(), 3),
    ];
    assert_eq!(ember_webgen::union_variant_counts(), expected);
}

#[test]
fn real_catalog_validates_against_the_generated_schema() {
    let bundle = bundle();
    let schema = bundle
        .files
        .iter()
        .find(|file| file.path == "schema/games.schema.json")
        .expect("games schema is emitted");
    let schema: Value = serde_json::from_slice(&schema.bytes).expect("schema is JSON");
    let catalog: Value = serde_json::from_slice(
        &fs::read(repository_path("web/games.json")).expect("catalog is readable"),
    )
    .expect("catalog is JSON");
    jsonschema::validator_for(&schema)
        .expect("schema compiles")
        .validate(&catalog)
        .expect("real catalog matches generated schema");
}

#[test]
#[allow(clippy::too_many_lines)]
fn written_manifest_matches_every_file_and_fixed_compiler_copy() {
    let temporary = tempfile::tempdir().expect("temporary directory is available");
    let out = temporary.path().join("target/web-generated/golden");
    let sentinel = out.join("pkg-types/sentinel");
    fs::create_dir_all(sentinel.parent().expect("sentinel has a parent"))
        .expect("pkg-types directory is writable");
    fs::write(&sentinel, b"keep").expect("sentinel is writable");
    let manifest = ember_webgen::write(&out, &bundle()).expect("bundle writes");
    let decoded: Manifest =
        serde_json::from_slice(&fs::read(out.join("manifest.json")).expect("manifest is readable"))
            .expect("manifest is JSON");
    assert_eq!(manifest, decoded);
    assert_eq!(manifest.source_sha, "golden");
    assert_eq!(manifest.template_source_hash, TEMPLATE_HASH);
    assert!(sentinel.is_file(), "generation preserves staged ABI types");
    assert_eq!(
        manifest.integer_64_fields,
        vec![
            exact("arena-core.BState.projectile_id"),
            exact("arena-core.C2S.input.view_tick"),
            exact("arena-core.S2C.game_joined.seed"),
            exact("arena-core.S2C.shot.projectile_id"),
            exact("arena-core.S2C.state.tick"),
            precise(
                "ember-boundary.GameRelease.bytes",
                "0..=9,007,199,254,740,991 bytes"
            ),
            precise(
                "ember-julibrot-app.FrameCaptureWire.frame_capture_scene_id",
                "checked-add scene submissions; even 1000 per second need 285000 years to reach 2^53"
            ),
            precise(
                "ember-julibrot-app.LevelTimingRecordWire.acceptance_us",
                "one measured interval; 2^53 microseconds exceeds 285 years"
            ),
            precise(
                "ember-julibrot-app.LevelTimingRecordWire.credit_wait_us",
                "one measured interval; 2^53 microseconds exceeds 285 years"
            ),
            precise(
                "ember-julibrot-app.LevelTimingRecordWire.dispatch_us",
                "one measured interval; 2^53 microseconds exceeds 285 years"
            ),
            precise(
                "ember-julibrot-app.LevelTimingRecordWire.reference_upload_us",
                "one measured interval; 2^53 microseconds exceeds 285 years"
            ),
            precise(
                "ember-julibrot-app.LevelTimingRecordWire.request_transfer_us",
                "one measured interval; 2^53 microseconds exceeds 285 years"
            ),
            precise(
                "ember-julibrot-app.LevelTimingRecordWire.scene_callback_observation_us",
                "one measured interval; 2^53 microseconds exceeds 285 years"
            ),
            precise(
                "ember-julibrot-app.LevelTimingRecordWire.scene_us",
                "one measured interval; 2^53 microseconds exceeds 285 years"
            ),
            precise(
                "ember-julibrot-app.LevelTimingRecordWire.warp_callback_observation_us",
                "one measured interval; 2^53 microseconds exceeds 285 years"
            ),
            precise(
                "ember-julibrot-app.LevelTimingRecordWire.warp_us",
                "one measured interval; 2^53 microseconds exceeds 285 years"
            ),
            precise(
                "ember-julibrot-app.LevelTimingRecordWire.worker_generation_us",
                "one measured interval; 2^53 microseconds exceeds 285 years"
            ),
            precise(
                "ember-julibrot-app.LevelTimingRecordWire.worker_reference_us",
                "one measured interval; 2^53 microseconds exceeds 285 years"
            ),
            precise(
                "ember-julibrot-app.LevelTimingRecordWire.worker_round_trip_callback_observation_us",
                "one measured interval; 2^53 microseconds exceeds 285 years"
            ),
            precise(
                "ember-julibrot-app.PageFactsWire.completed_scene_id",
                "checked-add scene submissions; even 1000 per second need 285000 years to reach 2^53"
            ),
            precise(
                "ember-julibrot-app.PageFactsWire.draft_iterations_discarded",
                "u32 active pixels times the page cap of 4096, below 2^44"
            ),
            precise(
                "ember-julibrot-app.PageFactsWire.draft_skipped_count",
                "one browser-session event per increment; 1000 per second need 285000 years to reach 2^53"
            ),
            precise(
                "ember-julibrot-app.PageFactsWire.horizon_pixels",
                "one active grid with a u32 pixel count, below 2^32"
            ),
            precise(
                "ember-julibrot-app.PageFactsWire.in_flight_scene_id",
                "checked-add scene submissions; even 1000 per second need 285000 years to reach 2^53"
            ),
            precise(
                "ember-julibrot-app.PageFactsWire.javascript_bundle_bytes",
                "one published bundle artifact, below the browser safe resource length of 2^53 bytes"
            ),
            precise(
                "ember-julibrot-app.PageFactsWire.logical_heap_bytes",
                "u32 grid records times 16 bytes per record, below 2^36"
            ),
            precise(
                "ember-julibrot-app.PageFactsWire.owner_epoch",
                "one browser-session event per increment; 1000 per second need 285000 years to reach 2^53"
            ),
            precise(
                "ember-julibrot-app.PageFactsWire.presented_scene_id",
                "checked-add scene submissions; even 1000 per second need 285000 years to reach 2^53"
            ),
            precise(
                "ember-julibrot-app.PageFactsWire.refreshes_without_scene",
                "one browser-session event per increment; 1000 per second need 285000 years to reach 2^53"
            ),
            precise(
                "ember-julibrot-app.PageFactsWire.relief_redraw_count",
                "one browser-session event per increment; 1000 per second need 285000 years to reach 2^53"
            ),
            precise(
                "ember-julibrot-app.PageFactsWire.reserved_heap_bytes",
                "u32 grid records times 16 bytes per record, below 2^36"
            ),
            precise(
                "ember-julibrot-app.PageFactsWire.scratch_bytes",
                "one GPU buffer constrained by the device buffer limit, below 2^53 bytes"
            ),
            precise(
                "ember-julibrot-app.PageFactsWire.scratch_copy_bytes",
                "u32 grid records times 16 bytes per record, below 2^36"
            ),
            precise(
                "ember-julibrot-app.PageFactsWire.uncertain_pixels",
                "one active grid with a u32 pixel count, below 2^32"
            ),
            precise(
                "ember-julibrot-app.PageFactsWire.warp_hold_count",
                "one browser-session event per increment; 1000 per second need 285000 years to reach 2^53"
            ),
            precise(
                "ember-julibrot-app.PageFactsWire.warp_source_scene_id",
                "checked-add scene submissions; even 1000 per second need 285000 years to reach 2^53"
            ),
            precise(
                "ember-julibrot-app.PageFactsWire.wasm_bundle_bytes",
                "one published bundle artifact, below the browser safe resource length of 2^53 bytes"
            ),
            precise(
                "ember-julibrot-app.PageFactsWire.worst_case_pixel_iterations",
                "u32 active pixels times the page cap of 4096, below 2^44"
            ),
            precise(
                "ember-julibrot-app.PresentationLedgerEntryWire.backdrop_scene_id",
                "viewer-local counter, even 1000 per second need 285000 years to reach 2^53"
            ),
            precise(
                "ember-julibrot-app.PresentationLedgerEntryWire.held_since_scene_id",
                "viewer-local counter, even 1000 per second need 285000 years to reach 2^53"
            ),
            precise(
                "ember-julibrot-app.PresentationLedgerEntryWire.present_us",
                "relative monotonic clock, 2^53 microseconds exceeds 285 years"
            ),
            precise(
                "ember-julibrot-app.PresentationLedgerEntryWire.refresh_id",
                "viewer-local counter, even 1000 per second need 285000 years to reach 2^53"
            ),
            precise(
                "ember-julibrot-app.PresentationLedgerEntryWire.request_revision",
                "viewer-local counter, even 1000 per second need 285000 years to reach 2^53"
            ),
            precise(
                "ember-julibrot-app.PresentationLedgerEntryWire.scene_id",
                "checked-add scene submissions; even 1000 per second need 285000 years to reach 2^53"
            ),
            precise(
                "ember-julibrot-app.PresentationLedgerEntryWire.stale_since_us",
                "relative monotonic clock, 2^53 microseconds exceeds 285 years"
            ),
            precise(
                "ember-julibrot-app.PresentationLedgerEntryWire.warp_id",
                "viewer-local counter, even 1000 per second need 285000 years to reach 2^53"
            ),
            precise(
                "ember-julibrot-app.WorkerPageFactsWire.epoch",
                "one browser-session event per increment; 1000 per second need 285000 years to reach 2^53"
            ),
            precise(
                "ember-lab-heap.BatchReport.generation",
                "0..=9,007,199,254,740,991 browser-session generation stays below 2^53"
            ),
            precise(
                "ember-lab-heap.ConformanceReport.generation",
                "0..=9,007,199,254,740,991 browser-session generation stays below 2^53"
            ),
            precise(
                "ember-lab-heap.DrawReport.generation",
                "0..=9,007,199,254,740,991 browser-session generation stays below 2^53"
            ),
            precise(
                "ember-lab-heap.DrawReport.per_frame_cpu_to_gpu_bytes",
                "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
            ),
            precise(
                "ember-lab-heap.DrawReport.scene_setup_cpu_to_gpu_bytes",
                "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
            ),
            exact("ember-lab-heap.EqualWorkSignature.index_hash"),
            exact("ember-lab-heap.EqualWorkSignature.kernel_hash"),
            exact("ember-lab-heap.EqualWorkSignature.pose_hash"),
            precise(
                "ember-lab-heap.EqualWorkSignature.submitted_edges",
                "0..=9,007,199,254,740,991 fixed lattice submitted edges"
            ),
            precise(
                "ember-lab-heap.FrameReport.generation",
                "0..=9,007,199,254,740,991 browser-session generation stays below 2^53"
            ),
            precise(
                "ember-lab-heap.FrameReport.gpu_copy_bytes",
                "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
            ),
            precise(
                "ember-lab-heap.InitReport.configured_layer_byte_budget",
                "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
            ),
            precise(
                "ember-lab-heap.InitReport.heap_bytes",
                "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
            ),
            precise(
                "ember-lab-heap.InitReport.scratch_bytes",
                "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
            ),
            precise(
                "ember-lab-heap.LabFacts.data_heap_bytes",
                "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
            ),
            precise(
                "ember-lab-heap.LabFacts.image_heap_bytes",
                "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
            ),
            precise(
                "ember-lab-heap.LabFacts.scene_setup_cpu_to_gpu_bytes",
                "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
            ),
            precise(
                "ember-lab-heap.Measurement.generation",
                "0..=9,007,199,254,740,991 browser-session generation stays below 2^53"
            ),
            precise(
                "ember-lab-heap.Measurement.per_frame_cpu_to_gpu_bytes",
                "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
            ),
            precise(
                "ember-lab-heap.SelectionReport.delivered_copies",
                "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
            ),
            precise(
                "ember-lab-heap.SelectionReport.generation",
                "0..=9,007,199,254,740,991 browser-session generation stays below 2^53"
            ),
            precise(
                "ember-lab-heap.SelectionReport.gpu_copy_bytes",
                "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
            ),
            precise(
                "ember-lab-heap.SelectionReport.ideal_vertex_invocations",
                "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
            ),
            precise(
                "ember-lab-heap.SelectionReport.layer_allocation_bytes",
                "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
            ),
            precise(
                "ember-lab-heap.SelectionReport.layer_slot_bytes",
                "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
            ),
            precise(
                "ember-lab-heap.SelectionReport.logical_output_bytes",
                "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
            ),
            precise(
                "ember-lab-heap.SelectionReport.requested_copies",
                "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
            ),
            precise(
                "ember-lab-heap.SelectionReport.requested_edges",
                "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
            ),
            precise(
                "ember-lab-heap.SelectionReport.reserved_output_bytes",
                "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
            ),
            precise(
                "ember-lab-heap.SelectionReport.scratch_bytes",
                "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
            ),
            precise(
                "ember-lab-heap.SelectionReport.submitted_indices",
                "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
            ),
            precise(
                "ember-lab-heap.StepFact.heap_frame_bytes",
                "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
            ),
            precise(
                "ember-lab-heap.StepFact.traditional_frame_bytes",
                "0..=9,007,199,254,740,991 WebGL2 bounded workload stays below 2^53"
            ),
            precise(
                "ember-lab-layer.CapabilityFacts.max_buffer_size",
                "0..=9,007,199,254,740,991 WebGL2 device bytes"
            ),
            precise(
                "ember-lab-layer.Grid1DLimit.address_elements",
                "0..=4,294,967,295 address elements"
            ),
            precise(
                "ember-lab-layer.Grid1DLimit.aggregate_byte_ceiling",
                "0..=9,007,199,254,740,991 WebGL2 device bytes"
            ),
            precise(
                "ember-lab-layer.Grid1DLimit.byte_budget_elements",
                "0..=9,007,199,254,740,991 layer budget elements"
            ),
            precise(
                "ember-lab-layer.Grid1DLimit.bytes_per_element",
                "0..=9,007,199,254,740,991 configured slot bytes"
            ),
            precise(
                "ember-lab-layer.Grid1DLimit.dimension_elements",
                "0..=9,007,199,254,740,991 WebGL2 dimension elements"
            ),
            precise(
                "ember-lab-layer.Grid1DLimit.max_elements",
                "0..=4,294,967,295 admitted elements"
            ),
            precise(
                "ember-lab-layer.StepCapacity.copies",
                "0..=9,007,199,254,740,991 fixed-ladder copies"
            ),
            precise(
                "ember-lab-layer.StepCapacity.output_bytes",
                "0..=9,007,199,254,740,991 fixed-ladder bytes"
            ),
            precise(
                "ember-lab-layer.StepCapacity.output_side",
                "0..=9,007,199,254,740,991 fixed-ladder side"
            ),
            precise(
                "ember-lab-layer.StepCapacity.requested_edges",
                "0..=9,007,199,254,740,991 fixed-ladder edges"
            ),
            precise(
                "ember-lab-layer.StepReport.delivered_edges",
                "0..=9,007,199,254,740,991 fixed-ladder edges"
            ),
            precise(
                "ember-lab-layer.StepReport.instances",
                "0..=4,294,967,295 instances"
            ),
            precise(
                "ember-lab-layer.StepReport.output_bytes",
                "0..=9,007,199,254,740,991 fixed-ladder bytes"
            ),
            precise(
                "ember-lab-layer.StepReport.requested_edges",
                "0..=9,007,199,254,740,991 fixed-ladder edges"
            ),
            precise(
                "ember-lab-layer.StepReport.shown_edges",
                "0..=4,294,967,295 shown edges"
            ),
            precise(
                "ember-loader.Event.loaded",
                "0..=9,007,199,254,740,991 browser resource bytes"
            ),
            precise(
                "ember-loader.Event.total",
                "0..=9,007,199,254,740,991 browser resource bytes"
            ),
            exact("fire-core.CarState.finish_tick"),
            exact("fire-core.S2C.state.tick"),
            exact("league-core.S2C.state.tick"),
        ]
    );
    assert_eq!(manifest.files.len(), 276);
    assert!(
        manifest
            .files
            .iter()
            .all(|file| !file.path.ends_with("manifest.json"))
    );
    for file in manifest.files {
        let bytes = fs::read(&file.path).expect("manifest path is readable");
        assert_eq!(bytes.len(), file.bytes);
        assert_eq!(digest(&bytes), file.sha256);
        if let Some(compiler_path) = file.compiler_path {
            assert_eq!(
                bytes,
                fs::read(compiler_path).expect("fixed compiler copy is readable")
            );
        }
    }
}

fn assert_behaviour_input(
    bundle: &RenderedBundle,
    rendered_path: &str,
    template_path: &str,
    expected_preamble: &str,
) {
    let rendered = text(bundle, rendered_path);
    let line_map = bundle
        .files
        .iter()
        .find(|file| file.path == format!("{rendered_path}.map.json"))
        .expect("the line map is emitted beside its input");
    let line_map: ember_webgen::RenderedLineMap =
        serde_json::from_slice(&line_map.bytes).expect("the line map is valid JSON");
    assert_eq!(line_map.rendered_path, rendered_path);
    assert_eq!(line_map.template_path, template_path);
    let first_body_line = line_map
        .lines
        .iter()
        .position(Option::is_some)
        .expect("a behaviour template has a body");
    assert_eq!(first_body_line, expected_preamble.lines().count());
    let mut expected = expected_preamble.as_bytes().to_vec();
    expected.extend(
        fs::read(repository_path(template_path)).expect("the behaviour template is readable"),
    );
    assert_eq!(rendered.as_bytes(), expected, "{rendered_path}");
    assert!(
        line_map.lines[..first_body_line]
            .iter()
            .all(Option::is_none)
    );
    assert_eq!(
        line_map.lines[first_body_line..],
        (1..=fs::read_to_string(repository_path(template_path))
            .expect("template is readable")
            .lines()
            .count())
            .map(Some)
            .collect::<Vec<_>>()
    );
}

const V30_BEHAVIOUR_TEMPLATES: [(&str, &str, &str); 12] = [
    (
        "ts/hosts.contract.d.ts",
        "web/hosts.contract.d.ts.j2",
        "// Generated from web/hosts.contract.d.ts.j2 at golden. Do not edit.\n\n",
    ),
    (
        "node-ts/tools/v30/hosts.contract.d.cts",
        "web/hosts.contract.d.ts.j2",
        "// Generated from web/hosts.contract.d.ts.j2 at golden. Do not edit.\n\n",
    ),
    (
        "node-ts/tools/v30/browser-killshot.cts",
        "tools/v30/browser-killshot.cts.j2",
        "// Generated from tools/v30/browser-killshot.cts.j2 at golden. Do not edit.\n\n",
    ),
    (
        "node-ts/tools/v30/browser-supplies.cts",
        "tools/v30/browser-supplies.cts.j2",
        "// Generated from tools/v30/browser-supplies.cts.j2 at golden. Do not edit.\nimport type { SupplySpawn } from '../../../ts/arena-core.js';\n\n",
    ),
    (
        "node-ts/tools/v30/network-killshot.cts",
        "tools/v30/network-killshot.cts.j2",
        "// Generated from tools/v30/network-killshot.cts.j2 at golden. Do not edit.\n\n",
    ),
    (
        "node-ts/tools/v30/public-release.cts",
        "tools/v30/public-release.cts.j2",
        "// Generated from tools/v30/public-release.cts.j2 at golden. Do not edit.\nimport type { GameCatalog, HostBook } from '../../../ts/ember-boundary.js';\n\n",
    ),
    (
        "node-ts/tools/v30/publish-arena.cts",
        "tools/v30/publish-arena.cts.j2",
        "// Generated from tools/v30/publish-arena.cts.j2 at golden. Do not edit.\nimport type { GameCatalog, HostBook } from '../../../ts/ember-boundary.js';\n\n",
    ),
    (
        "node-ts/tools/v30/release-book.cts",
        "tools/v30/release-book.cts.j2",
        "// Generated from tools/v30/release-book.cts.j2 at golden. Do not edit.\nimport type { HostBook, HostEntry } from '../../../ts/ember-boundary.js';\n\n",
    ),
    (
        "node-ts/tools/v30/release-book.test.cts",
        "tools/v30/release-book.test.cts.j2",
        "// Generated from tools/v30/release-book.test.cts.j2 at golden. Do not edit.\nimport type { HostBook, HostEntry } from '../../../ts/ember-boundary.js';\n\n",
    ),
    (
        "node-ts/tools/v30/release-scope.cts",
        "tools/v30/release-scope.cts.j2",
        "// Generated from tools/v30/release-scope.cts.j2 at golden. Do not edit.\nimport type { GameCatalog, Game } from '../../../ts/ember-boundary.js';\n\n",
    ),
    (
        "node-ts/tools/v30/release-scope.test.cts",
        "tools/v30/release-scope.test.cts.j2",
        "// Generated from tools/v30/release-scope.test.cts.j2 at golden. Do not edit.\nimport type { GameCatalog, GameRelease } from '../../../ts/ember-boundary.js';\n\n",
    ),
    (
        "node-ts/tools/v30/settings.test.cts",
        "tools/v30/settings.test.cts.j2",
        "// Generated from tools/v30/settings.test.cts.j2 at golden. Do not edit.\n\n",
    ),
];

const BEHAVIOUR_TEMPLATES: &[(&str, &str, &str)] = &[
    (
        "ts/hosts.ts",
        "web/hosts.ts.j2",
        "// Generated from web/hosts.ts.j2 at golden. Do not edit.\nimport type { HostBook, HostEntry, Mirror, ServerGameId } from './ember-boundary.js';\n\n",
    ),
    (
        "ts/loader.ts",
        "web/loader.ts.j2",
        "// Generated from web/loader.ts.j2 at golden. Do not edit.\nimport type { Phase, Status, Event, EventOutput } from './ember-loader.js';\nimport type { GameCatalog, GameRelease } from './ember-boundary.js';\n\n",
    ),
    (
        "ts/games/kings/v1/main.ts",
        "web/games/kings/v1/main.ts.j2",
        "// Generated from web/games/kings/v1/main.ts.j2 at golden. Do not edit.\nimport type { C2SOutput, EndReason, Kind, LastAction, LobbyInfoInput, Phase, PieceState, PlayerMeta, S2CInput, SeatState } from '../../../kings-core.js';\nimport type { EventOutput } from '../../../ember-loader.js';\nimport type { HostBook } from '../../../ember-boundary.js';\n\n",
    ),
    (
        "node-ts/games/kings/v1/main.test.mts",
        "web/games/kings/v1/main.test.mts.j2",
        "// Generated from web/games/kings/v1/main.test.mts.j2 at golden. Do not edit.\nimport type { C2SOutput, S2CInput } from '../../../../ts/kings-core.js';\n\n",
    ),
    (
        "ts/games/league/v4/ui.ts",
        "web/games/league/v4/ui.ts.j2",
        "// Generated from web/games/league/v4/ui.ts.j2 at golden. Do not edit.\nimport type { LobbyInfoOutput, PhaseOutput, SlotInfoOutput } from '../../../league-core.js';\nimport type { EventOutput } from '../../../ember-loader.js';\nimport type { HostBook } from '../../../ember-boundary.js';\n\n",
    ),
    (
        "node-ts/games/league/v4/ui.test.mts",
        "web/games/league/v4/ui.test.mts.j2",
        "// Generated from web/games/league/v4/ui.test.mts.j2 at golden. Do not edit.\n\n",
    ),
    (
        "ts/games/arena/v31/settings.ts",
        "web/games/arena/v31/settings.ts.j2",
        "// Generated from web/games/arena/v31/settings.ts.j2 at golden. Do not edit.\nimport type { SnapshotOutput } from '../../../arena.js';\n\n",
    ),
    (
        "ts/games/arena/v31/rumble.ts",
        "web/games/arena/v31/rumble.ts.j2",
        "// Generated from web/games/arena/v31/rumble.ts.j2 at golden. Do not edit.\n\n",
    ),
    (
        "ts/games/arena/v31/main.ts",
        "web/games/arena/v31/main.ts.j2",
        "// Generated from web/games/arena/v31/main.ts.j2 at golden. Do not edit.\nimport type { OnlineConfigInput } from '../../../arena.js';\nimport type { C2SOutput, LobbyInfoInput, S2CInput } from '../../../arena-core.js';\nimport type { EventOutput } from '../../../ember-loader.js';\nimport type { HostBook } from '../../../ember-boundary.js';\n\n",
    ),
    (
        "node-ts/games/arena/v31/main.test.mts",
        "web/games/arena/v31/main.test.mts.j2",
        "// Generated from web/games/arena/v31/main.test.mts.j2 at golden. Do not edit.\n\n",
    ),
    (
        "node-ts/hosts.test.mts",
        "web/hosts.test.mts.j2",
        "// Generated from web/hosts.test.mts.j2 at golden. Do not edit.\nimport type { GameCatalog, GameRelease, HostBook, HostEntry, Mirror, ServerGameId } from '../ts/ember-boundary.js';\n\n",
    ),
    (
        "node-ts/loader.test.mts",
        "web/loader.test.mts.j2",
        "// Generated from web/loader.test.mts.j2 at golden. Do not edit.\nimport type { Phase, Status, Event, EventOutput } from '../ts/ember-loader.js';\nimport type { GameCatalog, GameRelease } from '../ts/ember-boundary.js';\n\n",
    ),
    (
        "node-ts/check-hosts.mts",
        "deploy/check-hosts.mts.j2",
        "// Generated from deploy/check-hosts.mts.j2 at golden. Do not edit.\nimport type { GameCatalog, GameRelease, HostBook, HostEntry, Mirror, ServerGameId } from '../ts/ember-boundary.js';\n\n",
    ),
    (
        "node-ts/check-hosts.test.mts",
        "deploy/check-hosts.test.mts.j2",
        "// Generated from deploy/check-hosts.test.mts.j2 at golden. Do not edit.\nimport type { GameCatalog, GameRelease, HostBook, HostEntry, Mirror, ServerGameId } from '../ts/ember-boundary.js';\n\n",
    ),
    (
        "ts/games/fire/v2/race.ts",
        "web/games/fire/v2/race.ts.j2",
        "// Generated from web/games/fire/v2/race.ts.j2 at golden. Do not edit.\nimport type { C2SOutput, LobbyInfoInput, S2CInput } from '../../../fire-core.js';\nimport type { Event } from '../../../ember-loader.js';\n\n",
    ),
    (
        "ts/games/fire/v2/garage.ts",
        "web/games/fire/v2/garage.ts.j2",
        "// Generated from web/games/fire/v2/garage.ts.j2 at golden. Do not edit.\n\n",
    ),
    (
        "node-ts/fire.test.mts",
        "web/games/fire/v2/fire.test.mts.j2",
        "// Generated from web/games/fire/v2/fire.test.mts.j2 at golden. Do not edit.\nimport type { S2CInput } from '../ts/fire-core.js';\n\n",
    ),
    (
        "ts/games/end-game/v12/main.ts",
        "web/games/end-game/v12/main.ts.j2",
        "// Generated from web/games/end-game/v12/main.ts.j2 at golden. Do not edit.\nimport type { EventOutput } from '../../../ember-loader.js';\n\n",
    ),
    (
        "ts/games/end-game/v12/dialogue.ts",
        "web/games/end-game/v12/dialogue.ts.j2",
        "// Generated from web/games/end-game/v12/dialogue.ts.j2 at golden. Do not edit.\n\n",
    ),
    (
        "ts/games/end-game/v12/castle-audio.ts",
        "web/games/end-game/v12/castle-audio.ts.j2",
        "// Generated from web/games/end-game/v12/castle-audio.ts.j2 at golden. Do not edit.\n\n",
    ),
    (
        "ts/games/end-game/v12/castle-ui.ts",
        "web/games/end-game/v12/castle-ui.ts.j2",
        "// Generated from web/games/end-game/v12/castle-ui.ts.j2 at golden. Do not edit.\n\n",
    ),
    (
        "ts/games/end-game/v12/quality.ts",
        "web/games/end-game/v12/quality.ts.j2",
        "// Generated from web/games/end-game/v12/quality.ts.j2 at golden. Do not edit.\n\n",
    ),
    (
        "ts/games/end-game/v12/voice-lines.ts",
        "web/games/end-game/v12/voice-lines.ts.j2",
        "// Generated from web/games/end-game/v12/voice-lines.ts.j2 at golden. Do not edit.\n\n",
    ),
];

#[test]
fn behaviour_inputs_have_exact_bodies_and_adjacent_template_line_maps() {
    let bundle = bundle();
    let added_templates = [
        (
            "ts/labs/layer/index.ts",
            "web/labs/layer/index.ts.j2",
            "// Generated from web/labs/layer/index.ts.j2 at golden. Do not edit.\nimport type { DemoFactsOutput, StepReportOutput } from '../../ember-lab-layer.js';\n\n",
        ),
        (
            "ts/labs/heap/index.ts",
            "web/labs/heap/index.ts.j2",
            "// Generated from web/labs/heap/index.ts.j2 at golden. Do not edit.\nimport type { BatchReportOutput, ConformanceReportOutput, InitReportOutput, SelectionReportOutput } from '../../ember-lab-heap.js';\n\n",
        ),
        (
            "ts/labs/heap/bench.ts",
            "web/labs/heap/bench.ts.j2",
            "// Generated from web/labs/heap/bench.ts.j2 at golden. Do not edit.\nimport type { DrawReportOutput, MeasurementOutput } from '../../ember-lab-heap.js';\n\n",
        ),
        (
            "ts/labs/heap/spike.ts",
            "web/labs/heap/spike.ts.j2",
            "// Generated from web/labs/heap/spike.ts.j2 at golden. Do not edit.\nimport type { SpikeReportOutput } from '../../ember-lab-heap.js';\n\n",
        ),
        (
            "ts/hub.ts",
            "web/hub.ts.j2",
            "// Generated from web/hub.ts.j2 at golden. Do not edit.\nimport type { GameCatalog, GameRelease, HostBook } from './ember-boundary.js';\nimport type { LobbyInfoOutput as ArenaLobby } from './arena-core.js';\nimport type { LobbyInfoOutput as FireLobby } from './fire-core.js';\nimport type { LobbyInfoOutput as KingsLobby } from './kings-core.js';\nimport type { LobbyInfoOutput as LeagueLobby } from './league-core.js';\n\n",
        ),
        (
            "ts/games/arena/landing.ts",
            "web/games/arena/landing.ts.j2",
            "// Generated from web/games/arena/landing.ts.j2 at golden. Do not edit.\n\n",
        ),
        (
            "ts/games/league/landing.ts",
            "web/games/league/landing.ts.j2",
            "// Generated from web/games/league/landing.ts.j2 at golden. Do not edit.\n\n",
        ),
    ];
    for (rendered_path, template_path, expected_preamble) in added_templates {
        assert_behaviour_input(&bundle, rendered_path, template_path, expected_preamble);
    }
    for &(rendered_path, template_path, expected_preamble) in BEHAVIOUR_TEMPLATES {
        assert_behaviour_input(&bundle, rendered_path, template_path, expected_preamble);
    }
    for (rendered_path, template_path, expected_preamble) in V30_BEHAVIOUR_TEMPLATES {
        assert_behaviour_input(&bundle, rendered_path, template_path, expected_preamble);
    }
}

#[test]
fn behaviour_input_check_rejects_boundary_import_drift() {
    let mut bundle = bundle();
    let rendered = bundle
        .files
        .iter_mut()
        .find(|file| file.path == "ts/hosts.ts")
        .expect("the behaviour input is rendered");
    let source = String::from_utf8(rendered.bytes.clone()).expect("the rendered input is UTF-8");
    rendered.bytes = source
        .replace(
            "HostBook, HostEntry, Mirror, ServerGameId",
            "HostEntry, Mirror, ServerGameId",
        )
        .into_bytes();
    let result = std::panic::catch_unwind(|| {
        assert_behaviour_input(
            &bundle,
            "ts/hosts.ts",
            "web/hosts.ts.j2",
            "// Generated from web/hosts.ts.j2 at golden. Do not edit.\nimport type { HostBook, HostEntry, Mirror, ServerGameId } from './ember-boundary.js';\n\n",
        );
    });
    assert!(
        result.is_err(),
        "boundary import drift passed the exact-byte check"
    );
}

#[test]
fn diagnostics_keep_rendered_coordinates_and_add_template_coordinates() {
    let temporary = tempfile::tempdir().expect("temporary directory is available");
    let out = temporary.path().join("target/web-generated/golden");
    ember_webgen::write(&out, &bundle()).expect("bundle writes");
    let rendered = out.join("ts/hosts.ts");
    let input = format!(
        "{}(4,14): error TS2322: deliberate\n{}(2,1): error TS1000: preamble\n",
        rendered.display(),
        rendered.display()
    );
    let mapped = ember_webgen::map_diagnostics(&input).expect("diagnostics map");
    assert!(mapped.contains("web/hosts.ts.j2(1,14): error TS2322: deliberate"));
    assert!(mapped.contains(&format!("[rendered {}(4,14)]", rendered.display())));
    assert!(mapped.contains(&format!(
        "{}(2,1): error TS1000: preamble",
        rendered.display()
    )));
}

#[test]
fn declarations_preserve_direction_and_special_shapes() {
    let bundle = bundle();
    let boundary = text(&bundle, "ts/ember-boundary.d.ts");
    let arena = text(&bundle, "ts/arena-core.d.ts");
    let fire = text(&bundle, "ts/fire-core.d.ts");
    let loader = text(&bundle, "ts/ember-loader.d.ts");
    let league = text(&bundle, "ts/league-core.d.ts");
    let compat = text(&bundle, "ts/wasm-bindgen-compat.d.ts");
    assert!(!boundary.contains("[key: string]"));
    assert!(boundary.contains("`${G}_ws`"));
    assert!(
        boundary
            .contains("export type ServerGameId = \"arena\" | \"fire\" | \"kings\" | \"league\";")
    );
    assert!(boundary.contains("GameHostAddressKey<G extends ServerGameId = ServerGameId>"));
    assert!(boundary.contains("export type GameCatalog = GameCatalogInput;"));
    assert!(boundary.contains("export type GameRelease = GameReleaseInput;"));
    assert!(boundary.contains(
        "Precise 64-bit integer represented as number; bound: 0..=9,007,199,254,740,991 bytes."
    ));
    assert!(boundary.contains("\"bytes\"?: number | null;"));
    assert!(arena.contains("Exact 64-bit integer identity"));
    assert!(arena.contains("\"seed\": bigint;"));
    assert!(arena.contains("\"projectile_id\": bigint;"));
    let event_output = loader
        .split("export type EventOutput = {")
        .nth(1)
        .and_then(|rest| rest.split("\n};").next())
        .expect("EventOutput is emitted");
    assert!(event_output.contains("\"loaded\"?: number;"));
    assert!(!event_output.contains("\"loaded\"?: number | null;"));
    assert!(loader.contains("0..=9,007,199,254,740,991 browser resource bytes"));
    assert!(fire.contains("\"finish_tick\"?: bigint | null;"));
    assert!(fire.contains("\"tick\": bigint;"));
    assert!(league.contains("{\n  \"t\": \"cmd\";\n} & CmdInput"));
    assert!(league.contains("\"tick\": bigint;"));
    assert!(compat.contains("readonly dispose: unique symbol;"));
}

fn exact(path: &str) -> Integer64Field {
    Integer64Field {
        path: path.into(),
        representation: Integer64Representation::Exact,
        bound: None,
    }
}

fn precise(path: &str, bound: &str) -> Integer64Field {
    Integer64Field {
        path: path.into(),
        representation: Integer64Representation::Precise,
        bound: Some(bound.into()),
    }
}

fn text<'a>(bundle: &'a RenderedBundle, path: &str) -> &'a str {
    let bytes = &bundle
        .files
        .iter()
        .find(|file| file.path == path)
        .expect("declaration is emitted")
        .bytes;
    std::str::from_utf8(bytes).expect("declarations are UTF-8")
}
