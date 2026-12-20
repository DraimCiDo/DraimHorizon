fn horizon_chat_staff(
    accepted: bool,
    game: &crate::game::Game<'_>,
    system: bool,
    overlay: bool,
    sender: u128,
    chat_type: Option<i32>,
    player: Option<&mod_api::PlayerChatInfo>,
    line: &horizon_client::text::Text,
) -> bool {
    use crate::game::{claim_borders_chat_feed as model, claim_borders_chat_view as view};

    let marked = (|| {
        if !accepted
            || overlay
            || !game.native_on(crate::game::claim_borders::ID)
            || !crate::game::claim_borders_client::on_horizon(game)
        {
            return None;
        }
        let component = line.component();
        if system {
            if sender != 0 || player.is_some() {
                return None;
            }
            let staff =
                model::smp_staff_line(&line.plain(), &component, model::StaffOrigin::ServerSystem)?;
            return Some((component, staff));
        }
        let player = player?;
        let remote = game.remote.as_ref()?;
        let chat_type = remote.registries.name("minecraft:chat_type", chat_type?)?;
        if !model::smp_staff_player_candidate(&component, chat_type)
            || sender == 0
            || !remote.listed.contains(&sender)
        {
            return None;
        }
        let roster_name = &remote.tab_players.get(&sender)?.name;
        let unsigned = match player.unsigned_content.as_ref() {
            Some(text) => Some(horizon_client_lib::api_text::to_engine(text).ok()?.plain()),
            None => None,
        };
        let staff = model::smp_staff_line(
            &line.plain(),
            &component,
            model::StaffOrigin::Player {
                chat_type,
                roster_name,
                typed_body: &player.body,
                unsigned_body: unsigned.as_deref(),
            },
        )?;
        Some((component, staff))
    })();
    view::observe_staff(game, marked);
    accepted
}
