//! Compare the actual controller endpoints with newly sampled ground.
//! All screen indices here are top-down. Record rows increase upwards.

use super::*;
use std::time::Instant;
#[path = "views.rs"]
mod views;

const WITNESS: usize = 35 * W + 426;

const W: usize = EXTENT[0] as usize;
const N: usize = W * EXTENT[1] as usize;

// From the page JSON round trip in covered_relief_controller_poses. Keep the
// application dependency above the presenter. Use one reference for placement
// and the absolute selected point for escape sampling.
fn source(height: f64) -> Pose {
    let mut p = pose_with(steep_view(height));
    p.object.rho_13 = -0.163_226_878_231_798_52;
    p.object.rho_24 = p.object.rho_13;
    p.plane = construct_plane(p.object).unwrap();
    p.zoom_log2 = 1.258_789_062_5;
    p.map = screen_map(&p, EXTENT, 1.);
    p
}

fn screen_map(p: &Pose, [w, h]: [u32; 2], apron: f64) -> PoseMap {
    let mut map = screen_to_plane(
        &p.object,
        &p.view,
        p.zoom_log2,
        w,
        h,
        f64::from(w) / f64::from(h),
    )
    .unwrap();
    map.apron_scale = apron;
    PoseMap::Mapped(map)
}

fn destination(p: &Pose, large: bool) -> Pose {
    let (zoom_log2, centre_from_reference_px) = if large {
        (
            1.758_789_062_5,
            [192.233_061_394_445_4, -38.296_028_427_996_866],
        )
    } else {
        (
            1.358_398_437_5,
            [33.174_807_250_245_14, -6.608_974_295_747_31],
        )
    };
    Pose {
        zoom_log2,
        centre_from_reference_px,
        ..*p
    }
}

fn samples(p: &Pose, cap: u32) -> Vec<[f32; 4]> {
    let PoseMap::Mapped(map) = p.map else {
        unreachable!()
    };
    let centre = if p.zoom_log2 == 1.258_789_062_5 {
        ZOOM_CENTRE
    } else if p.zoom_log2 == 1.358_398_437_5 {
        [
            -0.437_284_665_641_647_36,
            -0.038_192_888_573_818_95,
            1.081_083_268_122_273_5,
            -0.215_904_780_589_628_36,
        ]
    } else {
        assert_eq!(p.zoom_log2, 1.758_789_062_5);
        [
            -0.407_583_549_543_711_9,
            -0.044_109_845_720_414_33,
            1.261_426_548_332_104_5,
            -0.251_832_166_522_178_77,
        ]
    };
    let sample = Pose {
        plane_origin: centre,
        zoom_log2: p.zoom_log2 - map.apron_scale.log2(),
        centre_from_reference_px: [0.; 2],
        ..*p
    };
    (0..p.grid_width * p.grid_height)
        .map(|i| {
            let x = f64::from(i % p.grid_width) + 0.5 - f64::from(p.grid_width) * 0.5;
            let y = f64::from(i / p.grid_width) + 0.5 - f64::from(p.grid_height) * 0.5;
            sample_with_cap(&sample, [x, y], EscapeParams::new(cap))
        })
        .collect()
}

// A different lattice samples the same requested picture. Convert positions
// and chart distances back to the full output units before comparing.
fn fresh(p: &Pose, extent: [u32; 2], apron: f64, cap: u32) -> Frame {
    let [w, h] = extent;
    let ratio = f64::from(EXTENT[0]) / f64::from(w);
    let pose = Pose {
        grid_width: w,
        grid_height: h,
        map: screen_map(p, extent, apron),
        centre_from_reference_px: p.centre_from_reference_px.map(|v| v / ratio),
        ..*p
    };
    let records = samples(&pose, cap);
    draw(&pose, &records, cap)
}

fn draw(pose: &Pose, records: &[[f32; 4]], cap: u32) -> Frame {
    let [width, height] = [pose.grid_width, pose.grid_height];
    let ratio = f64::from(EXTENT[0]) / f64::from(width);
    let PoseMap::Mapped(map) = pose.map else {
        unreachable!()
    };
    let apron = map.apron_scale;
    let vertices: Vec<_> = records
        .iter()
        .enumerate()
        .map(|(i, &r)| {
            let x = i as u32 % width;
            let y = i as u32 / width;
            let mut vertex = scene_vertex_at_screen(
                pose,
                [grid_screen(x, width), grid_screen(y, height)],
                [f64::from(x), f64::from(y)],
                r,
                Rule::Fixed,
                Mapping::FloorAtCap(cap),
            );
            vertex.x *= ratio;
            vertex.y *= ratio;
            vertex.chart = vertex.chart.map(|c| c * ratio * apron);
            vertex
        })
        .collect();
    rasterize([width, height], &vertices, records, Rule::Fixed)
}

fn separation(a: &Frame, b: &Frame, i: usize) -> f64 {
    let (Some(left), Some(right)) = (a.chart[i], b.chart[i]) else {
        return f64::INFINITY;
    };
    (left[0] - right[0]).hypot(left[1] - right[1])
}

fn agrees(a: &Frame, b: &Frame, i: usize) -> bool {
    classes_agree(
        record_class(a.cause[i], a.record[i].unwrap()),
        record_class(b.cause[i], b.record[i].unwrap()),
    )
}

fn census(label: &str, draw: &Frame, ground: &Frame, reach: f64) {
    let mut counts = [0usize; 7];
    let mut holes = vec![false; N];
    let mut distances = Vec::new();
    for (i, hole) in holes.iter_mut().enumerate() {
        if draw.covered[i] && ground.covered[i] {
            distances.push(separation(draw, ground, i));
        }
        let class = match (draw.covered[i], ground.covered[i]) {
            (false, false) if draw.stretch_discarded[i] => 0,
            (false, false) => 1,
            (false, true) => {
                *hole = true;
                2
            }
            (true, false) => 3,
            (true, true) if separation(draw, ground, i) > reach => 4,
            (true, true) if !agrees(draw, ground, i) => 5,
            _ => 6,
        };
        counts[class] += 1;
    }
    assert_eq!(counts.iter().sum::<usize>(), N);
    distances.sort_unstable_by(f64::total_cmp);
    println!(
        "p95={} max={}",
        distances[distances.len() * 95 / 100],
        distances.last().unwrap()
    );
    println!(
        "{label} rejected-empty empty missing extra far resolution agree {counts:?} largest={}",
        largest_connected_region(&holes)
    );
}

fn patch(i: usize) -> impl Iterator<Item = usize> {
    (i - 2 * W..=i + 2 * W)
        .step_by(W)
        .flat_map(|j| j - 2..=j + 2)
}

fn describe(label: &str, frame: &Frame, i: usize) {
    println!(
        "{label} {:?} {:?} depth={} triangle={:?} record={:?} rgb={:?}",
        frame.cause[i],
        frame.chart[i],
        frame.depth[i],
        frame.triangle[i],
        frame.record[i],
        frame.colour[i]
    );
}

fn transitions(keep: &Frame, guard: &Frame, ground: &Frame, reach: f64) -> Vec<usize> {
    (0..N)
        .filter(|&i| {
            keep.covered[i]
                && ground.covered[i]
                && !guard.covered[i]
                && guard.stretch_discarded[i]
                && separation(keep, ground, i) > reach
        })
        .collect()
}

fn compare(large: bool, height: f64, cap: u32) {
    let from = source(height);
    let to = destination(&from, large);
    let reach =
        ((to.zoom_log2 - from.zoom_log2).exp2() + 1.) * core::f64::consts::FRAC_1_SQRT_2 + 1e-9;
    let apron = ember_julibrot_math::scene_footprint(&to.object, &to.view, 480, 270)
        .unwrap()
        .apron_scale;
    println!(
        "height={height} cap={cap} q={} reach={reach} apron={apron}",
        to.zoom_log2
    );
    let records = samples(&from, cap);
    let pose = relief_redraw_source_pose(&from, EXTENT, &to).unwrap();
    let clock = Instant::now();
    let keep = render_frame(&pose, &records, Rule::Fixed, Mapping::FloorAtCap(cap));
    let t1 = clock.elapsed();
    let guard = render_frame(
        &pose,
        &records,
        Rule::Guarded {
            excess_px: REDRAW_STRETCH_EXCESS_PX,
        },
        Mapping::FloorAtCap(cap),
    );
    let t2 = clock.elapsed();
    let coarse = fresh(&to, [480, 270], apron, cap);
    let t3 = clock.elapsed();
    let ground = fresh(&to, EXTENT, 1., cap);
    println!(
        "CPU keep={t1:?} guard={:?} coarse={:?} fresh={:?}",
        t2.checked_sub(t1).unwrap(),
        t3.checked_sub(t2).unwrap(),
        clock.elapsed().checked_sub(t3).unwrap()
    );
    census("keep", &keep, &ground, reach);
    census("guard", &guard, &ground, reach);
    census(
        "coarse",
        &coarse,
        &ground,
        (2. * apron + 1.) * core::f64::consts::FRAC_1_SQRT_2,
    );
    let coarse_reach = (2. * apron + 1.) * core::f64::consts::FRAC_1_SQRT_2;
    let mut fills = [0usize; 5];
    let mut composed = [0usize; 3];
    let mut empty = [0usize; 2];
    let mut statuses = [0usize; 4];
    let mut residual = vec![false; N];
    for (i, hole) in residual.iter_mut().enumerate() {
        if ground.covered[i] || coarse.covered[i] {
            composed[0] += 1;
            composed[1] += usize::from(!keep.covered[i]);
            composed[2] += usize::from(!guard.covered[i]);
        }
        if !ground.covered[i] {
            let screen = [(i % W) as f64 - 479.5, 269.5 - (i / W) as f64];
            empty[usize::from(map_plane_offset(&to, screen).is_some())] += 1;
            fills[4] += usize::from(coarse.covered[i]);
            continue;
        }
        let status = match ground.cause[i] {
            Cause::Interior => 0,
            Cause::ExteriorFloor | Cause::LiftedEscape => 1,
            Cause::Horizon => 2,
            _ => 3,
        };
        statuses[status] += 1;
        if !guard.covered[i] {
            let group = if !coarse.covered[i] {
                *hole = true;
                0
            } else if separation(&coarse, &ground, i) > coarse_reach {
                1
            } else if agrees(&coarse, &ground, i) {
                2
            } else {
                3
            };
            fills[group] += 1;
        }
    }
    println!(
        "fresh interior/escape/horizon/other={statuses:?} empty unmapped/mapped={empty:?} guard holes left/far/agree/resolution, backdrop only={fills:?} largest={} centre separation={}",
        largest_connected_region(&residual),
        separation(&keep, &ground, 270 * W + 480)
    );
    println!("fresh union, missing keep, missing guard {composed:?}");
    let bridges = transitions(&keep, &guard, &ground, reach);
    let recovered = bridges.iter().filter(|&&i| coarse.covered[i]).count();
    let near = bridges
        .iter()
        .filter(|&&i| separation(&coarse, &ground, i) <= coarse_reach)
        .count();
    println!(
        "bridges={} coarse hits={recovered} near={near}",
        bridges.len()
    );
    if cap == CAP && height == 3.565 {
        let fine = fresh(&to, [1920, 1080], 1., cap);
        let mid = fresh(&to, [1440, 810], 1., cap);
        let mut candidates = vec![false; N];
        for &i in &bridges {
            let [a, b] = ground.chart[i].unwrap();
            let point = to.plane.local_point([a / 240., b / 240.]);
            let value = ember_julibrot_math::RetainedValueSample {
                record_height: record_height(ground.record[i].unwrap()),
            };
            let Ok(pc) = ember_julibrot_math::ProjectedSample::from_local_point(&to, point, value)
            else {
                continue;
            };
            let error = (pc.screen[0] + 479.5 - (i % W) as f64)
                .hypot(269.5 - pc.screen[1] - (i / W) as f64);
            candidates[i] = error < 0.25
                && separation(&ground, &fine, i) < 1.5
                && separation(&ground, &mid, i) < 1.5
                && agrees(&ground, &fine, i)
                && agrees(&ground, &mid, i)
                && keep.depth[i] < ground.depth[i]
                && separation(&keep, &ground, i) > 8.;
        }
        let mut ranked: Vec<_> = bridges
            .iter()
            .copied()
            .filter(|&i| {
                candidates[i] && (3 * W..N - 3 * W).contains(&i) && (2..W - 2).contains(&(i % W))
            })
            .collect();
        ranked.sort_by_key(|&i| {
            std::cmp::Reverse((
                patch(i).filter(|&j| candidates[j]).count(),
                separation(&keep, &ground, i) as u32,
            ))
        });
        if large {
            assert_eq!(ranked.first(), Some(&WITNESS));
            assert!(separation(&coarse, &ground, WITNESS) > coarse_reach);
            let held = fresh(&from, EXTENT, 1., CAP);
            describe("held", &held, WITNESS);
            for (name, arm) in [("keep", &keep), ("fresh", &ground), ("coarse", &coarse)] {
                let [u, v] = arm.chart[WITNESS].unwrap();
                let value = ember_julibrot_math::RetainedValueSample {
                    record_height: record_height(arm.record[WITNESS].unwrap()),
                };
                let point = to.plane.local_point([u / 240., v / 240.]);
                let projected =
                    ember_julibrot_math::ProjectedSample::from_local_point(&to, point, value)
                        .unwrap();
                println!("{name} reprojected {projected:?}");
            }
            for (name, arm, threshold) in [
                ("keep", &keep, reach),
                ("guard", &guard, reach),
                ("coarse", &coarse, coarse_reach),
            ] {
                let pixels = patch(WITNESS)
                    .map(|j| {
                        if !ground.covered[j] {
                            '?'
                        } else if !arm.covered[j] {
                            '.'
                        } else if separation(arm, &ground, j) > threshold {
                            'X'
                        } else if agrees(arm, &ground, j) {
                            '='
                        } else {
                            '~'
                        }
                    })
                    .collect::<String>();
                println!("patch {name} {pixels}");
            }
            let half = [480, 270];
            let reduced = Pose {
                grid_width: 480,
                grid_height: 270,
                map: screen_map(&from, half, 1.),
                ..from
            };
            let redraw = relief_redraw_source_pose(&from, half, &to).unwrap();
            let reduced = draw(&redraw, &samples(&reduced, cap), cap);
            census(
                "half source",
                &reduced,
                &ground,
                (2. * (to.zoom_log2 - from.zoom_log2).exp2() + 1.)
                    * core::f64::consts::FRAC_1_SQRT_2,
            );
            describe("half source", &reduced, WITNESS);
        }
        for &i in ranked.iter().take(2) {
            println!(
                "candidate {i} ({},{}) patch={}",
                i % W,
                i / W,
                patch(i).filter(|&j| candidates[j]).count()
            );
            describe("keep", &keep, i);
            describe("ground", &ground, i);
            describe("coarse", &coarse, i);
            describe("fine", &fine, i);
            describe("mid", &mid, i);
            for j in keep.triangle[i] {
                let r = records[j as usize];
                let v = scene_vertex(
                    &pose,
                    j % 960,
                    j / 960,
                    r,
                    Rule::Fixed,
                    Mapping::InteriorAtFloor,
                );
                println!(
                    " {j} {r:?} x={} y={} chart={:?}",
                    v.x + 480.,
                    270. - v.y,
                    v.chart
                );
            }
        }
        println!("stable {}", ranked.len());
    }
}

#[test]
#[ignore = "full-frame release measurement"]
fn covered_relief_pixels() {
    compare(false, 3.565, CAP);
    compare(true, 3.565, CAP);
    compare(true, 2.165, CAP);
    compare(true, 3.565, 128);
    let flat = source(0.);
    let records = samples(&flat, CAP);
    let identity = render_frame(&flat, &records, Rule::Fixed, Mapping::InteriorAtFloor);
    let guard = render_guarded_relief_redraw(&flat, &flat, &records);
    assert!(identity.covered.iter().all(|v| *v));
    assert_eq!(identity.covered, guard.covered);
    assert!(identity.record.iter().eq(&guard.record));
}
