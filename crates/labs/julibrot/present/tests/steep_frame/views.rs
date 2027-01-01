//! Post-visibility point coverage. Never connect separated winners with a new face.

use super::*;
use ember_julibrot_math::{ReconstructedSample, RetainedValueSample, SourceDepthRecord};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Hit {
    source: usize,
    pixel: usize,
    chart: [f64; 2],
    depth: f64,
    record: [f32; 4],
}

fn point(
    source: usize,
    pixel: usize,
    frame: &Frame,
    pose: &Pose,
    target: &Pose,
) -> Option<(usize, Hit)> {
    let [u_coord, v_coord] = frame.chart[pixel]?;
    let record = frame.record[pixel]?;
    if record[3] != 0. {
        return None;
    }
    let screen = [
        (pixel % W) as f64 + 0.5 - 480.,
        270. - ((pixel / W) as f64 + 0.5),
    ];
    // Undo the observer depth mapping on the winning fragment. Do not
    // reconstruct the lifted sample by intersecting the base plane.
    let near = 0.1;
    let far = 4. * pose.view.distance_four;
    let distance = near * far / (far - frame.depth[pixel] * (far - near));
    let unit = 4. / f64::from(pose.grid_width);
    let narrow = |v: f64| f64::from(v as f32);
    let receipt = SourceDepthRecord {
        a_f: narrow(u_coord * unit),
        b_f: narrow(v_coord * unit),
        zeta_f: narrow(distance),
        valid: true,
    };
    let value = RetainedValueSample {
        record_height: record_height(record),
    };
    let sample =
        ReconstructedSample::from_source_receipt(pose, screen, receipt, value, 0.25, 0.01).ok()?;
    // Both source cameras use the same exact anchor. The target displacement
    // goes from the source anchor to the new centre, so subtract it here.
    let shift = target.centre_from_reference_px.map(|v| -v);
    let projected = sample.project_from_anchor(target, shift, 0.).ok()?;
    let x = (projected.screen[0] + 480.).floor();
    let y = (270. - projected.screen[1]).floor();
    if !(0.0..960.).contains(&x)
        || !(0.0..540.).contains(&y)
        || !(0.0..=1.0).contains(&projected.raster_depth)
    {
        return None;
    }
    let scale = (target.zoom_log2 - pose.zoom_log2).exp2() / unit;
    let chart = [
        receipt.a_f * scale + shift[0],
        receipt.b_f * scale + shift[1],
    ];
    Some((
        y as usize * W + x as usize,
        Hit {
            source,
            pixel,
            chart,
            depth: projected.raster_depth,
            record,
        },
    ))
}

fn project(id: usize, pose: &Pose, target: &Pose) -> Vec<(usize, Hit)> {
    let start = Instant::now();
    let frame = fresh(pose, EXTENT, 1., CAP);
    let drawn = start.elapsed();
    let visible = frame.covered.iter().filter(|v| **v).count();
    let points: Vec<_> = (0..N)
        .filter_map(|i| point(id, i, &frame, pose, target))
        .collect();
    println!(
        "view {id} visible={visible} hits={} source={drawn:?} to target={:?}",
        points.len(),
        start.elapsed().checked_sub(drawn).unwrap()
    );
    let accepted = (0..N)
        .filter(|&i| point(id, i, &frame, pose, pose).is_some_and(|(j, _)| i == j))
        .count();
    println!("self returns={accepted}");
    points
}

fn resolve(views: &[&[(usize, Hit)]]) -> Vec<Option<Hit>> {
    let start = Instant::now();
    let mut buffer: Vec<Option<Hit>> = vec![None; N];
    let mut overlap = 0;
    let mut writes = 0;
    for view in views {
        for &(i, hit) in *view {
            if let Some(old) = buffer[i] {
                overlap += 1;
                // A fixed source and sample id settle only exact depth ties.
                if (old.depth, old.source, old.pixel) <= (hit.depth, hit.source, hit.pixel) {
                    continue;
                }
            }
            buffer[i] = Some(hit);
            writes += 1;
        }
    }
    println!(
        "resolve {} overlap={overlap} writes={writes} wall={:?}",
        views.len(),
        start.elapsed()
    );
    buffer
}

fn grade(hit: Option<Hit>, reference: &Frame, i: usize, reach: f64) -> usize {
    let Some(h) = hit else {
        return usize::from(reference.covered[i]);
    };
    let Some([a, b]) = reference.chart[i] else {
        return 2;
    };
    if (h.chart[0] - a).hypot(h.chart[1] - b) > reach {
        return 3;
    }
    if classes_agree(
        record_class(cause_of(h.record, FLOOR_FRACTION), h.record),
        record_class(reference.cause[i], reference.record[i].unwrap()),
    ) {
        5
    } else {
        4
    }
}

fn report(label: &str, buffer: &[Option<Hit>], ground: &Frame, reach: f64, bridges: &[usize]) {
    let mut local = [0usize; 6];
    for &i in bridges {
        local[grade(buffer[i], ground, i, reach)] += 1;
    }
    println!("bridge subset {local:?}");
    let mut counts = [0usize; 6];
    let mut missing = vec![false; N];
    for (i, &hit) in buffer.iter().enumerate() {
        let g = grade(hit, ground, i, reach);
        counts[g] += 1;
        missing[i] = g == 1;
    }
    let window = patch(WITNESS)
        .map(|i| ['?', '.', '+', 'X', '~', '='][grade(buffer[i], ground, i, reach)])
        .collect::<String>();
    println!("patch {label} {window}");
    println!(
        "{label} empty missing extra far resolution agree {counts:?} largest={} witness={:?}",
        largest_connected_region(&missing),
        buffer[WITNESS]
    );
}

#[test]
#[ignore = "full-frame release measurement"]
fn whole_views() {
    let a = source(3.565);
    let to = destination(&a, true);
    let reach =
        ((to.zoom_log2 - a.zoom_log2).exp2() + 1.) * core::f64::consts::FRAC_1_SQRT_2 + 1e-9;
    let ground = fresh(&to, EXTENT, 1., CAP);
    let [chart_x, chart_y] = ground.chart[WITNESS].unwrap();
    let unit = 4. / 960.;
    let value = RetainedValueSample {
        record_height: record_height(ground.record[WITNESS].unwrap()),
    };
    let frame = to.plane.local_point([chart_x * unit, chart_y * unit]);
    let pc = ember_julibrot_math::ProjectedSample::from_local_point(&to, frame, value).unwrap();
    println!("self {pc:?}");
    assert!((pc.screen[0] + 53.5).hypot(pc.screen[1] - 234.5) < 0.25);
    let frame = to.plane.local_point([
        (chart_x + to.centre_from_reference_px[0]) * unit / (to.zoom_log2 - a.zoom_log2).exp2(),
        (chart_y + to.centre_from_reference_px[1]) * unit / (to.zoom_log2 - a.zoom_log2).exp2(),
    ]);
    let pc = ember_julibrot_math::ProjectedSample::from_local_point(&a, frame, value).unwrap();
    println!("source {pc:?}");
    let first = project(0, &a, &to);
    let one = resolve(&[&first]);
    let bridges = {
        let records = samples(&a, CAP);
        let pose = relief_redraw_source_pose(&a, EXTENT, &to).unwrap();
        let keep = render_frame(&pose, &records, Rule::Fixed, Mapping::InteriorAtFloor);
        let guard = render_frame(
            &pose,
            &records,
            Rule::Guarded {
                excess_px: REDRAW_STRETCH_EXCESS_PX,
            },
            Mapping::InteriorAtFloor,
        );
        transitions(&keep, &guard, &ground, reach)
    };
    report("A", &one, &ground, reach, &bridges);
    let translation = to.centre_from_reference_px;
    let ratio = (to.zoom_log2 - a.zoom_log2).exp2();
    assert!(one[WITNESS].is_none());
    // Each run retains only A and one B. Change the viewing direction,
    // preserving the slice, zoom and height. The last phase deliberately
    // uses the answer to centre the witness on a source sample.
    for (name, x, y) in [
        ("normal", 0., 0.),
        ("half", 0.5, 0.5),
        (
            "aimed",
            (chart_x + translation[0]) / ratio + 0.5,
            (chart_y + translation[1]) / ratio + 0.5,
        ),
    ] {
        let mut b = a;
        b.view.camera = [0.; 10];
        b.view.camera[1] = -std::f64::consts::FRAC_PI_2 - a.object.rho_13;
        b.view.camera[4] = b.view.camera[1];
        b.view.camera_translation = [-x * unit, -y * unit, 0., 0., 0.];
        b.map = screen_map(&b, EXTENT, 1.);
        println!("{name} translation={:?}", b.view.camera_translation);
        let other = project(1, &b, &to);
        let both = resolve(&[&first, &other]);
        let reverse = resolve(&[&other, &first]);
        assert!(both.iter().eq(&reverse));
        report("AB", &both, &ground, reach, &bridges);
        if name == "aimed" {
            assert_eq!(grade(both[WITNESS], &ground, WITNESS, reach), 5);
            assert_eq!(both[WITNESS].unwrap().source, 1);
        }
        let mut changes = [0usize; 5];
        for (i, (&previous, &current)) in one.iter().zip(&both).enumerate() {
            let before = grade(previous, &ground, i, reach);
            let after = grade(current, &ground, i, reach);
            match (before, after) {
                (1, 5) => changes[0] += 1,
                (1, 4) => changes[1] += 1,
                (1, 3) => changes[2] += 1,
                (4 | 5, 3) => changes[3] += 1,
                (3, 4 | 5) => changes[4] += 1,
                _ => {}
            }
        }
        println!("holes to agreement/resolution/far, near to far, far to near {changes:?}");
    }
}
