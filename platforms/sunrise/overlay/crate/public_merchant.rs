use mod_api::{ClientHost, MenuClick, MenuRef, MerchantOffer, ScreenView, ScreenWidgetId};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

struct Run {
    menu: MenuRef,
    owner: (u128, u64),
    id: ScreenWidgetId,
    rect: [f32; 4],
    row: usize,
    index: Option<usize>,
    offers: Vec<MerchantOffer>,
    phase: Phase,
    at: Instant,
    rounds: u8,
}

enum Phase {
    Ready,
    Waiting(i32, i32),
    Refill(i32),
}
static RUN: Mutex<Option<Run>> = Mutex::new(None);
pub(crate) fn stop() {
    *RUN.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn eligible(shift: bool, handled: bool, button: i32, double: bool, menu: Option<&str>) -> bool {
    shift && handled && button == 0 && !double && menu == Some("minecraft:merchant")
}

pub(crate) fn pressed(
    host: &mut dyn ClientHost,
    screen: &ScreenView<'_>,
    button: i32,
    modifiers: u32,
    double: bool,
    handled: bool,
) {
    stop();
    if crate::TEST_PREVIEW
        || !host.on("draimhorizon")
        || !eligible(modifiers == 1, handled, button, double, screen.menu)
        || screen.id != "inventory"
        || screen.mod_screen.is_some()
    {
        return;
    }
    let Some(player) = host.local_player() else {
        return;
    };
    let Some(menu) = player.container_menu(host) else {
        return;
    };
    if menu.slot_count(host) != Some(39) || !matches!(menu.carried(host), Some(None)) {
        return;
    }
    let Ok(Some(offers)) = menu.merchant_offers(host) else {
        return;
    };
    if offers.is_empty() || offers.len() > 256 {
        return;
    }
    let Some(widgets) = host.screen_widgets() else {
        return;
    };
    let mut buttons = widgets
        .children()
        .iter()
        .filter(|b| {
            b.visible && b.active && b.message.is_none() && b.rect[2] == 88. && b.rect[3] == 20.
        })
        .collect::<Vec<_>>();
    buttons.sort_by(|a, b| a.rect[1].total_cmp(&b.rect[1]));
    if buttons.len() != offers.len().min(7)
        || !buttons
            .windows(2)
            .all(|p| p[0].rect[0] == p[1].rect[0] && p[1].rect[1] - p[0].rect[1] == 20.)
    {
        return;
    }
    let Some((row, b)) = buttons
        .iter()
        .enumerate()
        .find(|(_, b)| crate::ui_style::contains(b.rect, screen.mouse))
    else {
        return;
    };
    *RUN.lock().unwrap_or_else(|e| e.into_inner()) = Some(Run {
        menu,
        owner: (player.uuid(), player.entity().epoch().get()),
        id: b.id,
        rect: b.rect,
        row,
        index: None,
        offers,
        phase: Phase::Ready,
        at: Instant::now(),
        rounds: 0,
    });
}

fn same_price(a: &MerchantOffer, b: &MerchantOffer) -> bool {
    a.base_cost_a == b.base_cost_a
        && a.cost_b == b.cost_b
        && a.result == b.result
        && a.special_price_diff == b.special_price_diff
        && a.demand == b.demand
        && a.price_multiplier == b.price_multiplier
        && a.max_uses == b.max_uses
        && !b.out_of_stock()
}

fn step(
    host: &mut dyn ClientHost,
    r: &mut Run,
    current: Option<(usize, Option<usize>, usize)>,
) -> Option<()> {
    let (scroll, focused, selected) = current?;
    let index = scroll.checked_add(r.row)?;
    if selected != index
        || focused != Some(r.row)
        || r.index.is_some_and(|i| i != index)
        || r.rounds >= 96
        || r.at.elapsed() > Duration::from_secs(2)
        || !host.on("draimhorizon")
        || !host.window_focused()
        || host.is_paused()
        || host.reload_overlay_visible()
        || host.modifiers().bits != 1
        || !crate::ui_style::contains(r.rect, host.cursor())
    {
        return None;
    }
    r.index = Some(index);
    let player = host.local_player()?;
    if (player.uuid(), player.entity().epoch().get()) != r.owner
        || player.container_menu(host)? != r.menu
        || r.menu.kind(host)?? != "minecraft:merchant"
        || r.menu.carried(host)?.is_some()
    {
        return None;
    }
    let b = host.screen_widgets()?.child(r.id)?;
    if !b.active || !b.visible || b.rect != r.rect {
        return None;
    }
    if r.at.elapsed() < Duration::from_millis(200) {
        return Some(());
    }
    let offers = r.menu.merchant_offers(host).ok()??;
    let offer = offers.get(index)?;
    if offers.len() != r.offers.len() || !same_price(r.offers.get(index)?, offer) {
        return None;
    }
    let revision = r.menu.state_id(host)?;
    match r.phase {
        Phase::Waiting(uses, old) => {
            if revision == old || offer.uses <= uses {
                return Some(());
            }
            if !host.screen_widgets()?.press(r.id) {
                return None;
            }
            r.phase = Phase::Refill(revision);
        }
        Phase::Refill(old) if revision == old => return Some(()),
        _ => {
            let a = r.menu.slot(host, 0)?;
            let b = r.menu.slot(host, 1)?;
            let Some(result) = r.menu.slot(host, 2)? else {
                return Some(());
            };
            if !offer.satisfied_by(host, a.as_ref(), b.as_ref())
                || result != offer.result
                || r.menu.state_id(host) != Some(revision)
            {
                return None;
            }
            if !r.menu.click(host, &[MenuClick::QuickMove { slot: 2 }]) {
                return None;
            }
            r.phase = Phase::Waiting(offer.uses, revision);
            r.rounds += 1;
        }
    }
    r.at = Instant::now();
    Some(())
}

pub fn frame(host: &mut dyn ClientHost, current: Option<(usize, Option<usize>, usize)>) {
    let run = RUN.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(mut r) = run
        && step(host, &mut r, current).is_some()
    {
        *RUN.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
    }
}

#[test]
fn only_handled_shift_clicks_on_merchant_offers_can_arm() {
    let m = Some("minecraft:merchant");
    assert!(eligible(true, true, 0, false, m));
    assert!(!eligible(false, true, 0, false, m));
    assert!(!eligible(true, false, 0, false, m));
    assert!(!eligible(true, true, 0, true, m));
    assert!(!eligible(true, true, 1, false, m));
    assert!(!eligible(
        true,
        true,
        0,
        false,
        Some("minecraft:generic_9x6")
    ));
}
