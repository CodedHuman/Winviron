use super::{
    Canvas, Color, Light,
    backdrop::{self, View},
    life::{Parcel, Pose},
    mix,
    world::{Action, point},
};

#[derive(Clone, Copy)]
struct Outfit {
    coat: Color,
    trim: Color,
    hair: Color,
    skin: Color,
    cap: bool,
    apron: bool,
}

const WARDROBE: [Outfit; 4] = [
    Outfit {
        coat: 0x88764e,
        trim: 0xc0a375,
        hair: 0x4c382d,
        skin: 0xb98160,
        cap: true,
        apron: false,
    },
    Outfit {
        coat: 0x526f65,
        trim: 0xd0a773,
        hair: 0x3b2d31,
        skin: 0xa36850,
        cap: false,
        apron: true,
    },
    Outfit {
        coat: 0x9e6056,
        trim: 0xd7bb93,
        hair: 0x775243,
        skin: 0xd6a07b,
        cap: false,
        apron: false,
    },
    Outfit {
        coat: 0x687091,
        trim: 0xbc9470,
        hair: 0x534234,
        skin: 0xc58963,
        cap: true,
        apron: false,
    },
];

pub(super) fn draw(
    c: &mut Canvas,
    view: &View,
    light: Light,
    poses: &[Pose; 4],
    seconds: f64,
    winter: bool,
    rain: f32,
) {
    let mut sorted = [0, 1, 2, 3];
    sorted.sort_by(|&a, &b| poses[a].at.1.total_cmp(&poses[b].at.1));
    for id in sorted {
        if !poses[id].visible {
            continue;
        }
        let at = point(poses[id].at);
        let shadow = if poses[id].action == Action::Skate {
            47
        } else {
            94
        };
        for dy in -1i32..=5 {
            for dx in -4i32..=10 {
                let px = (at.0 + dx, at.1 + dy);
                let reach = (dx - dy).abs() * 2 + dy.abs() * 2;
                if reach < 12 && !view.occludes(px, at.1) {
                    c.blend(px, 0x202b32, shadow * (12 - reach as u32) / 12);
                }
            }
        }
    }
    for id in sorted {
        if !poses[id].visible {
            continue;
        }
        resident(
            c,
            view,
            light,
            poses[id],
            WARDROBE[id],
            seconds,
            winter,
            rain,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn resident(
    c: &mut Canvas,
    view: &View,
    light: Light,
    pose: Pose,
    outfit: Outfit,
    t: f64,
    winter: bool,
    rain: f32,
) {
    let (x, y) = point(pose.at);
    let moving = matches!(pose.action, Action::Walk | Action::Skate);
    let side = pose.facing.0.abs() > pose.facing.1.abs() * 0.78;
    let sign = if pose.facing.0 < 0.0 { -1 } else { 1 };
    let back = !side && pose.facing.1 < 0.0;
    let lean = if moving && side { sign } else { 0 };
    let sway = if moving {
        (pose.stride * 0.44).sin()
    } else {
        0.0
    };
    let bounce = i32::from(moving && sway.abs() > 0.76);
    let bend = i32::from(
        matches!(
            pose.action,
            Action::Harvest | Action::Gather | Action::Sow | Action::Shovel
        ) && (t * 1.8).sin() > -0.2,
    ) * 2;
    let seated = i32::from(pose.action == Action::Rest) * 2;
    let shift = bend + seated - bounce;
    let shade = ((158i32 - view.illuminance((x, y)) as i32) / 2).clamp(0, 49) as u32;
    let tint = |color| mix(backdrop::lit(color, light), 0x354353, shade);
    let seam = tint(0x3f3431);
    let boot = tint(0x594238);
    let cloth = tint(outfit.coat);
    let light_cloth = tint(mix(outfit.coat, outfit.trim, 96));
    let cuff = tint(outfit.trim);
    let skin = tint(outfit.skin);
    let hair = tint(outfit.hair);
    let mut pen = |dx: i32, dy: i32, w: i32, h: i32, color| {
        for py in y + dy..y + dy + h {
            for px in x + dx..x + dx + w {
                if !view.occludes((px, py), y)
                    && let Some(i) = backdrop::pixel((px, py))
                {
                    c.pixels[i] = color;
                }
            }
        }
    };

    // Legs on different phases, with separate silhouettes for a stride and a glide.
    let stride = (sway
        * if pose.action == Action::Skate {
            3.0
        } else {
            2.0
        })
    .round() as i32;
    for foot in [-1, 1] {
        let (leg_x, leg_y) = if side {
            (foot + stride * foot, foot.max(0) - 1)
        } else {
            (foot * 2, stride * foot / 2 - 1)
        };
        pen(leg_x - 1, leg_y - 4 + seated, 2, 4, seam);
        pen(leg_x - 1, leg_y + seated - 1, 2 + i32::from(side), 2, boot);
        if pose.action == Action::Skate {
            pen(leg_x - 2, leg_y + 1, 4, 1, tint(0xbfced2));
        }
    }

    let shoulder = if side { 5 } else { 7 };
    pen(-shoulder / 2 + lean, -12 + shift, shoulder, 3, light_cloth);
    pen(
        -shoulder / 2,
        -9 + shift,
        shoulder,
        if winter { 7 } else { 6 },
        cloth,
    );
    pen(shoulder / 2 - 1, -10 + shift, 2, 6, mix(cloth, seam, 82));
    pen(-shoulder / 2, -5 + shift, shoulder, 1, mix(cloth, seam, 96));
    if outfit.apron && !back && !side {
        pen(-2, -9 + shift, 4, 5, tint(0xa99b79));
        pen(-2, -6 + shift, 4, 1, cuff);
    } else if winter || outfit.apron {
        pen(-3 + lean, -11 + shift, 6, 2, cuff);
        pen(if side { sign } else { -2 }, -9 + shift, 2, 3, cuff);
    }
    let arm = if moving {
        (sway * 1.8).round() as i32
    } else {
        gesture(pose.action, t)
    };
    for arm_side in [-1, 1] {
        let ax = arm_side * (shoulder / 2 + 1) + lean;
        let ay = -10 + shift + arm * arm_side;
        pen(
            ax - 1,
            ay,
            2,
            4,
            if arm_side < 0 { light_cloth } else { cloth },
        );
        pen(ax - 1, ay + 3, 1, 1, skin);
    }

    // A small head and longer body keep the residents in scale with the plate.
    let head = -16 + shift;
    pen(-2 + lean, head, 4, 2, hair);
    pen(-3 + lean, head + 1, 6, 3, hair);
    if !back {
        let face = lean + if side { sign } else { 0 };
        pen(face - 2, head + 2, 4, 3, skin);
        pen(face + sign, head + 2, 1, 1, tint(0x6c4c3c));
        pen(
            face - 1,
            head + 2,
            1,
            1,
            tint(mix(outfit.skin, 0xeccba5, 86)),
        );
    } else {
        pen(-2 + lean, head + 3, 4, 2, hair);
    }
    if outfit.cap {
        pen(-2 + lean, head - 1, 4, 2, light_cloth);
        pen(-3 + lean, head + 1, 6, 1, cuff);
    } else {
        pen(
            -3 + lean,
            head + 1,
            3,
            2,
            tint(mix(outfit.hair, 0x98816c, 47)),
        );
    }

    match pose.parcel {
        Parcel::Produce => {
            pen(-3, -8 + shift, 6, 4, tint(0x9c633e));
            pen(-3, -9 + shift, 6, 1, tint(0xd0a272));
            pen(-2, -10 + shift, 2, 1, tint(0x8d9b55));
            pen(1, -10 + shift, 1, 2, tint(0xb7794b));
        }
        Parcel::Timber => {
            pen(-4, -8 + shift, 8, 3, tint(0x815136));
            pen(1, -8 + shift, 3, 1, tint(0xc49a66));
        }
        Parcel::Groceries => {
            let handle = if side { sign * 4 } else { 3 };
            pen(handle, -6 + shift, 2, 2, tint(0xb18b5f));
            pen(handle - 1, -4 + shift, 4, 3, tint(0xbb9c65));
            pen(handle - 1, -3 + shift, 1, 2, tint(0x9d784e));
        }
        Parcel::Fish if pose.action != Action::Fish => {
            pen(3, -7 + shift, 3, 4, tint(0x94aa9a));
            pen(4, -5 + shift, 2, 2, tint(0x648382));
            pen(5, -8 + shift, 1, 2, tint(0xc9c4a7));
        }
        Parcel::Fish | Parcel::Empty => {}
    }
    if pose.action == Action::Shovel {
        let lift = (t * 3.6).sin();
        let reach = 5 + ((1.0 - lift) * 2.0) as i32;
        for i in 0..=reach {
            pen(i * sign, -8 + i * 7 / reach + shift, 1, 2, tint(0x92694c));
        }
        pen(reach * sign - 2, -2 + shift, 5, 3, tint(0x65757f));
        pen(reach * sign - 1, -2 + shift, 4, 1, tint(0xccdee1));
        if lift > 0.3 {
            for i in 0..7 {
                pen(
                    sign * (reach + i),
                    -2 - (lift * f64::from(i)).round() as i32,
                    1,
                    1,
                    tint(0xe4e8ef),
                );
            }
        }
    }
    if rain > 0.17
        && matches!(
            pose.action,
            Action::Walk | Action::Rest | Action::Chat | Action::Watch
        )
    {
        // A segmented, tipped canopy. The front edge clears the face.
        let dx = lean + sign;
        let top = -24 + shift;
        pen(dx + 2, top + 7, 1, 9, tint(0x725540));
        pen(dx, top - 1, 1, 2, seam);
        for (row, half) in [2i32, 4, 6, 7, 8, 9, 9, 9].into_iter().enumerate() {
            for k in -half..=half {
                let scallop = i32::from(row == 7 && (k + 10) % 5 <= 1);
                let panel = if k < -half / 3 {
                    mix(outfit.trim, 0xffd295, 86)
                } else if k <= half / 3 {
                    mix(outfit.coat, outfit.trim, 84)
                } else {
                    mix(outfit.coat, 0x253446, 70)
                };
                let edge = k.abs() == half || row == 7;
                pen(
                    dx + k,
                    top + row as i32 - scallop,
                    1,
                    1,
                    if edge {
                        tint(mix(panel, 0x322c38, 104))
                    } else {
                        tint(panel)
                    },
                );
            }
        }
    }
    if pose.action == Action::Water {
        let pour = i32::from((t * 2.7).sin() >= -0.2);
        let dy = if pose.facing.1 > 4.0 { 2 } else { 0 };
        pen(sign * 5 - 1, -7 + shift + dy, 4, 4, tint(0x799399));
        pen(sign * 7, -6 + shift + dy, 3, 1, tint(0xabc0b6));
        if pour > 0 {
            for i in 0..5 {
                let k = ((t * 13.0 + f64::from(i * 3)) % 10.0) as i32;
                pen(
                    sign * (8 + k / 2),
                    -5 + shift + dy + k,
                    1,
                    1,
                    tint(0xacc8c5),
                );
            }
        }
    }
    if pose.action == Action::Fish {
        let lift = ((t * 2.4).sin() * 2.0) as i32;
        for i in 0..22 {
            pen(i, -7 - i / 4 - lift * i / 21, 1, 1, tint(0xa1865e));
        }
        let (bx, by) = super::world::fishing_float((x, y), t);
        let drop = by - y + 12 + lift;
        for i in 0..=21 {
            pen(21 + i, -12 - lift + i * drop / 21, 1, 1, tint(0x9cb4a6));
        }
        if view.is_water((bx, by)) {
            pen(bx - x, by - y, 2, 1, tint(0xd0845d));
        }
    }
}

fn gesture(action: Action, t: f64) -> i32 {
    let phase = (t * 3.0).sin();
    match action {
        Action::Chat if phase > 0.38 => 3,
        Action::Browse if phase > 0.15 => 2,
        Action::Harvest | Action::Gather | Action::Collect | Action::Stock => (phase * 2.0) as i32,
        Action::Blind => 4,
        Action::Sow => (phase * 2.0) as i32,
        Action::Warm => 2,
        _ => 0,
    }
}
