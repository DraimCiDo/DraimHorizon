//! Placement origin and orientation, not a reconstruction of schematic blocks.
//! No file, texture or world mutation is needed to draw this editing aid.
use crate::{public_schematic_keys, schematic_places};
use mod_api::{
    ClientHost, HudMode, RenderableSection, WorldDepth, WorldDrawContext, WorldLine,
    WorldRenderView,
};

const RANGE: f64 = 64.0;
const X: u32 = 0xfffc_6b63;
const Y: u32 = 0xff69_dc80;
const Z: u32 = 0xff68_a3ff;

fn visible(origin: [i32; 3], eye: [f64; 3], sections: &[RenderableSection]) -> bool {
    let center = origin.map(|x| f64::from(x) + 0.5);
    let distance = (0..3).map(|i| (center[i] - eye[i]).powi(2)).sum::<f64>();
    let section = origin.map(|x| x.div_euclid(16) * 16);
    distance <= RANGE * RANGE && sections.iter().any(|s| s.origin == section)
}

/// Three axes stay strictly inside the origin block, even on a section edge.
/// Apply the same mirror and rotation as placement edits; no new orientation convention.
fn axes(origin: [i32; 3], rotation: u8) -> [WorldLine; 3] {
    let center = origin.map(|x| f64::from(x) + 0.5);
    [([1, 0, 0], X), ([0, 1, 0], Y), ([0, 0, 1], Z)].map(|(basis, color)| {
        let dir = schematic_places::place(basis, [0; 3], rotation);
        let end = std::array::from_fn(|i| center[i] + 0.44 * f64::from(dir[i]));
        WorldLine::new(center, end, color, 3.0, WorldDepth::Tested)
    })
}

pub fn submit(host: &dyn ClientHost, view: &WorldRenderView<'_>, draw: &mut dyn WorldDrawContext) {
    if !host.on("draimhorizon") || !host.playing() || host.hud_mode() != HudMode::AllVisible {
        return;
    }
    let Some(player) = host.local_player() else {
        return;
    };
    let Some(server) = host
        .client_session()
        .client_server()
        .and_then(|s| s.address)
    else {
        return;
    };
    let Some(dim) = player.dimension(host) else {
        return;
    };
    if dim.to_string() != view.camera.dimension {
        return;
    }
    let scope = format!("{server}#{dim}");
    let owner = (player.uuid(), player.entity().epoch().get());
    let Some((origin, rotation)) = public_schematic_keys::selected_anchor(owner, &scope) else {
        return;
    };
    if !visible(origin, view.camera_position(), view.sections) {
        return;
    }
    let Some(level) = player.level(host) else {
        return;
    };
    if host
        .chunk(level, [origin[0].div_euclid(16), origin[2].div_euclid(16)])
        .is_none()
    {
        return;
    }
    let _ = draw.lines(&axes(origin, rotation));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn origin_must_be_in_the_rendered_section_including_below_zero() {
        let sections = [RenderableSection::new([-16, -16, 16], [[0.0; 3]; 2], true)];
        let o = [-1, -2, 16];
        assert!(visible(o, [-1.0, -2.0, 16.0], &sections));
        assert!(!visible(o, [0.0, -2.0, 16.0], &[]));
        assert!(!visible([-1, 0, 16], [0.0, -2.0, 16.0], &sections));
        assert!(!visible(o, [99.0, -2.0, 16.0], &sections));
        assert!(!visible(o, [f64::NAN; 3], &sections));
    }
    #[test]
    fn mirror_then_rotate_axes_stay_inside_the_one_checked_block() {
        let origin = [-16, -1, 15];
        let lines = axes(origin, 5); // mirror Z, then rotate clockwise
        assert!(lines[0].to[2] > lines[0].from[2]);
        assert!(lines[2].to[0] > lines[2].from[0]);
        for rotation in 0..12 {
            for line in axes(origin, rotation) {
                for pt in [line.from, line.to] {
                    assert_eq!(pt.map(|n| n.floor() as i32), origin);
                }
                assert_eq!(line.depth, WorldDepth::Tested);
            }
        }
    }
}
