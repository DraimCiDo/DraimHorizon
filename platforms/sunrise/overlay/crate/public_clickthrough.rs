use mod_api::{
    BlockHit, BlockPos, ClientHost, ClientPickEvent, ClipBlock, ClipFluid, ClipOutcome,
    CollisionContext, CrosshairTarget as Target,
};

fn storage(name: &str) -> bool {
    name.strip_prefix("minecraft:").is_some_and(|id| {
        matches!(
            id,
            "chest"
                | "trapped_chest"
                | "ender_chest"
                | "barrel"
                | "hopper"
                | "dropper"
                | "dispenser"
                | "furnace"
                | "blast_furnace"
                | "smoker"
                | "brewing_stand"
                | "crafter"
                | "shulker_box"
        ) || id.ends_with("_shulker_box")
    })
}

fn frame_support(bounds: [[f64; 3]; 2], pos: [i32; 3], face: [i32; 3]) -> bool {
    let [lo, hi] = bounds;
    if face.iter().map(|n| n.unsigned_abs() as u64).sum::<u64>() != 1 {
        return false;
    }
    (0..3).all(|a| {
        let span = hi[a] - lo[a];
        let offset = (hi[a] + lo[a]) * 0.5 - (pos[a] as f64 + 0.5);
        if face[a] != 0 {
            (0.01..=0.125).contains(&span) && (0.49..=0.59).contains(&(offset * face[a] as f64))
        } else {
            (0.5..=1.0).contains(&span) && offset.abs() < 0.01
        }
    })
}

fn support(host: &dyn ClientHost, e: &ClientPickEvent<'_>) -> Option<Target> {
    if crate::TEST_PREVIEW
        || !host.on("draimhorizon")
        || !host.playing()
        || !host.window_focused()
        || !host.is_mouse_grabbed()
        || host.observed_screen_id().is_some()
        || host.local_item_use().is_some()
        || host.modifiers().shift()
        || *e.result != e.original
        || !host
            .vanilla_key_mapping("key.use")
            .ok()?
            .is_down(host)
            .ok()?
        || host
            .vanilla_key_mapping("key.attack")
            .ok()?
            .is_down(host)
            .ok()?
    {
        return None;
    }
    let player = host.local_player()?;
    if player.is_secondary_use_active(host)? || player.entity().spectator(host)? {
        return None;
    }
    let level = player.level(host)?;
    let [frames, signs] = crate::public_inventory_sort::interactions();
    let Target::Block { pos, state, hit } = e.block_candidate? else {
        return None;
    };
    let block = [pos.x, pos.y, pos.z];
    if hit.inside || level.block_state(host, block)? != state {
        return None;
    }
    let raw = host.block_state_string(state)?;
    let name = raw.split('[').next()?;
    match e.original? {
        Target::Entity { entity, .. }
            if frames && storage(name) && e.original == e.entity_candidate =>
        {
            let kind = entity.kind(host)?.id(host)?;
            if !matches!(
                kind.as_ref(),
                "minecraft:item_frame" | "minecraft:glow_item_frame"
            ) {
                return None;
            }
            frame_support(entity.bounding_box(host)?, block, hit.face).then_some(Target::Block {
                pos,
                state,
                hit,
            })
        }
        Target::Block { .. }
            if signs && e.original == e.block_candidate && e.entity_candidate.is_none() =>
        {
            let facing = raw.split_once('[').and_then(|(_, props)| {
                props
                    .trim_end_matches(']')
                    .split(',')
                    .find_map(|p| p.strip_prefix("facing="))
            });
            let target = crate::clickthrough::supporting_sign(name, block, facing)?;
            let state = level.block_state(host, target)?;
            if !storage(host.block_state_string(state)?.split('[').next()?) {
                return None;
            }
            let delta: [f64; 3] = std::array::from_fn(|a| hit.point[a] - e.origin[a]);
            let length = delta.iter().map(|v| v * v).sum::<f64>().sqrt();
            if !(0.01..4.5).contains(&length) {
                return None;
            }
            let dir = delta.map(|v| v / length);
            let (face, entry) = crate::clickthrough::support_hit(e.origin, dir, target, 4.5)?;
            let adjacent = crate::clickthrough::supporting_frame(block, face)?;
            if adjacent != target {
                return None;
            }
            let end = std::array::from_fn(|a| e.origin[a] + dir[a] * 4.5);
            let from = std::array::from_fn(|a| entry[a] + dir[a] * 0.0001);
            let ClipOutcome::Hit(h) = level
                .clip(
                    host,
                    from,
                    end,
                    ClipBlock::Outline,
                    ClipFluid::None,
                    CollisionContext::Entity(player.entity()),
                )
                .ok()?
            else {
                return None;
            };
            if h.miss || h.world_border || h.block != target {
                return None;
            }
            let face = if h.inside {
                face
            } else {
                use mod_api::BlockFace::*;
                match h.face {
                    Down => [0, -1, 0],
                    Up => [0, 1, 0],
                    North => [0, 0, -1],
                    South => [0, 0, 1],
                    West => [-1, 0, 0],
                    East => [1, 0, 0],
                    _ => return None,
                }
            };
            let [x, y, z] = target;
            Some(Target::Block {
                pos: BlockPos::new(x, y, z),
                state,
                hit: BlockHit::new(if h.inside { entry } else { h.location }, face, false),
            })
        }
        _ => None,
    }
}

pub(crate) fn pick(host: &dyn ClientHost, e: &mut ClientPickEvent<'_>) {
    if let Some(target) = support(host, e) {
        *e.result = Some(target);
    }
}

#[test]
fn only_attached_frames_on_the_hit_face_and_storage_are_eligible() {
    let bounds = [[0.125, 0.125, 1.0], [0.875, 0.875, 1.0625]];
    assert!(frame_support(bounds, [0; 3], [0, 0, 1]));
    assert!(!frame_support(bounds, [0; 3], [0, 0, -1]));
    assert!(!frame_support(bounds, [0, 0, -1], [0, 0, 1]));
    assert!(!frame_support(bounds, [1, 0, 0], [0, 0, 1]));
    assert!(storage("minecraft:blue_shulker_box"));
    assert!(!storage("mod:blue_shulker_box"));
    assert!(!storage("minecraft:oak_sign"));
}
