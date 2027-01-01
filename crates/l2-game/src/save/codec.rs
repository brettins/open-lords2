use super::*;

use l2_kingdom::county::MAX_COUNTIES;
use l2_kingdom::industry::BankruptcyAction;
use l2_kingdom::realm::MAX_REALMS;
use l2_kingdom::report::{Message, SeasonReport};
use l2_kingdom::{EventKind, Kingdom, Pass, SEASON_PIPELINE};
use l2_net::canonical::{Canonical, CodecError, Decode, Encode, Reader};
use crate::game::Game;
use crate::screens::setup::MAP_COUNT;

pub(super) fn encode_prefix(game: &Game, owners: &[(u8, crate::net::InstallId)], out: &mut Canonical) {
    out.section("player");
    out.u8(game.player);
    out.u32(game.map_slot as u32);
    out.bool(game.custom_map.is_some());
    if let Some(m) = &game.custom_map {
        out.u64(m.id);
        out.str(&m.name);
    }
    out.u8(game.selected);
    out.u32(game.turns_played);
    // **Block 174, `DAT_005440C8`** — the turn clock's whole seconds, and the
    // only word of it in the file. See
    // [`crate::turn_clock::TurnClock::from_save`].
    out.i32(game.turn_clock.remaining());

    out.section("realms");
    out.u32(MAX_REALMS as u32);
    out.raw(&game.realm_colour);
    for name in &game.player_names {
        out.raw(name.bytes());
    }
    for gold in &game.gold_last {
        out.i32(*gold);
    }

    out.section("anchors");
    out.u32(MAX_COUNTIES as u32);
    out.raw(&game.anchor_x);
    out.raw(&game.anchor_y);
    for posted in &game.event_posted {
        out.bool(*posted);
    }

    out.section("report");
    out.option(game.last_report.as_ref(), encode_report);

    // The campaign: `DAT_0053F640`, `DAT_0053F258` and `DAT_0053F0C4`.
    //
    // **The ending messages are no longer here; the whole ring is, below.** They
    // used to be a `Vec<Ending>` of their own with the note that the queue is
    // empty at every point a person can save. That stopped being true the moment
// the messages were *shown*: a person can now
    // save on the campaign map with three obituaries still queued behind the one
    // on screen, and a save that dropped them would be a save that can never be
    // won. `docs/decisions.md` C113.
    //
    // `[D]`, and now measured: the original **drops the whole ring on a load**.
    // `Save_Read` (`0x004ADFE6`) opens with `Msg_Reset()` (`004a0000.c:5930`)
    // and `g_messagePending` (`0x00565484`), `g_messageQueueHead` (`0x00543FD0`)
    // and `g_messageQueueTail` (`0x00553EC4`) are in no save block, so nothing
    // reads them back — `node tools/kingdom/savedump.js layout`. C113 keeps them
    // anyway, for the reason above.
    out.section("campaign");
    let c = &game.campaign;
    out.u8(match c.track {
        crate::victory::Track::First => 0,
        crate::victory::Track::Second => 1,
    });
    out.u32(c.map as u32);
    out.u8(c.outcome.value());
    out.u8(c.ranking.leader);
    out.u8(c.ranking.trailer);
    out.u8(c.ranking.opponents_remaining);
    out.u8(c.ranking.realms_in_play);
    out.u8(game.game_type as u8);

    encode_messages(out, game);

    // The four battle blocks of `Save_Write`'s table are written whether or not
    // one is running — `g_battlefield` (`0x005440E0`), `g_battleMen`
    // (`0x00554480`), the missiles (`0x0057A100`) and `g_battleUnits`
    // (`0x00566520`) are all-zero in `battle-before.sav` and set in
    // `noorders-start.sav`. Ours carries the same thing behind one tag.
    out.section("battle");
    out.option(game.battle.as_deref(), |c, b| b.encode(c));

    // C257: who played each realm of a network game, for the room to seat by.
    out.section("network");
    out.seq(owners, |c, &(realm, install)| {
        c.u8(realm);
        c.raw(&install.0);
    });
    out.end_section();

    // [D] ours, C320, #346: the original's blocks 15-17 (`g_mapZoom`, `g_mapStartCol`, `g_mapStartRow`), as the near view.
    out.section("view");
    out.option(game.map_near_view.as_ref(), |c, &(row, col)| {
        c.i32(row);
        c.i32(col);
    });
    out.bool(game.map_zoom_far);
    out.end_section();
}

fn encode_messages(out: &mut Canonical, game: &Game) {
    out.section("messages");
    let (q, open) = (&game.messages, game.messages.open().copied());
    out.u8(u8::from(open.is_some()));
    if let Some(r) = open {
        encode_record(out, &r);
        out.u32(q.timer() as u32);
    }
    let waiting = q.waiting();
    out.u32(waiting.len() as u32);
    for r in &waiting {
        encode_record(out, r);
    }
}

fn encode_record(out: &mut Canonical, r: &crate::message::Record) {
    out.u8(r.to);
    out.u8(r.from);
    out.u32(r.group as u32);
    out.u32(r.variant as u32);
    out.u8(r.category);
    out.u8(r.county);
    out.u8(r.spare);
    out.u32(r.payload as u32);
}

fn decode_record(input: &mut Reader<'_>) -> Result<crate::message::Record, LoadError> {
    Ok(crate::message::Record {
        to: input.u8()?,
        from: input.u8()?,
        group: input.u32()? as u16,
        variant: input.u32()? as i32,
        category: input.u8()?,
        county: input.u8()?,
        spare: input.u8()?,
        payload: input.u32()? as i32,
    })
}

fn decode_messages(input: &mut Reader<'_>) -> Result<crate::message::MessageQueue, LoadError> {
    let mut q = crate::message::MessageQueue::new();
    if input.u8()? != 0 {
        let r = decode_record(input)?;
        let timer = input.u32()? as i32;
        q.reopen(r, timer);
    }
    let count = input.u32()? as usize;
    if count > crate::message::RING {
        return Err(bad_count(input, count, "queued messages"));
    }
    for _ in 0..count {
        q.restore(decode_record(input)?);
    }
    Ok(q)
}

fn decode_campaign(input: &mut Reader<'_>) -> Result<crate::victory::Campaign, LoadError> {
    use crate::victory::{Campaign, Track, CAMPAIGN_LENGTH};
    use l2_kingdom::victory::Outcome;

    let track = match input.u8()? {
        0 => Track::First,
        1 => Track::Second,
        other => return Err(bad_count(input, other as usize, "campaign track")),
    };
    let map = input.u32()? as usize;
    if map > CAMPAIGN_LENGTH {
        return Err(bad_count(input, map, "campaign map"));
    }
    let outcome_byte = input.u8()?;
    let outcome = Outcome::from_value(outcome_byte)
        .ok_or_else(|| bad_count(input, outcome_byte as usize, "outcome"))?;
    let ranking = l2_kingdom::victory::Ranking {
        leader: input.u8()?,
        trailer: input.u8()?,
        opponents_remaining: input.u8()?,
        realms_in_play: input.u8()?,
    };
    Ok(Campaign { track, map, outcome, ranking })
}

pub(super) fn decode_prefix(input: &mut Reader<'_>, kingdom: Kingdom, version: u32) -> Result<Game, LoadError> {
    let player = input.u8()?;
    if player as usize >= MAX_REALMS {
        return Err(LoadError::Player(player));
    }
    let map_slot = input.u32()?;
    let custom_map = match input.bool()? {
        true => Some(crate::game::custom_maps::MapRef { id: input.u64()?, name: input.str()?.to_string() }),
        false => None,
    };
    if custom_map.is_none() && map_slot as usize >= MAP_COUNT {
        return Err(LoadError::MapSlot(map_slot));
    }
    let selected = input.u8()?;
    if selected != 0 && selected as usize > kingdom.county_count {
        return Err(LoadError::Selected(selected));
    }
    let turns_played = input.u32()?;
    let turn_clock = crate::turn_clock::TurnClock::from_save(input.i32()?);

    let realms = input.u32()? as usize;
    if realms != MAX_REALMS {
        return Err(bad_count(input, realms, "realm count"));
    }
    let mut realm_colour = [0u8; MAX_REALMS];
    realm_colour.copy_from_slice(input.raw(MAX_REALMS)?);
    let mut player_names = [crate::text::PlayerName::EMPTY; MAX_REALMS];
    for slot in player_names.iter_mut() {
        let mut bytes = [0u8; crate::text::PLAYER_NAME_LEN];
        bytes.copy_from_slice(input.raw(crate::text::PLAYER_NAME_LEN)?);
        *slot = crate::text::PlayerName::from_bytes(bytes);
    }
    let mut gold_last = [0i32; MAX_REALMS];
    for slot in gold_last.iter_mut() {
        *slot = input.i32()?;
    }

    let counties = input.u32()? as usize;
    if counties != MAX_COUNTIES {
        return Err(bad_count(input, counties, "county count"));
    }
    let mut anchor_x = [0u8; MAX_COUNTIES];
    anchor_x.copy_from_slice(input.raw(MAX_COUNTIES)?);
    let mut anchor_y = [0u8; MAX_COUNTIES];
    anchor_y.copy_from_slice(input.raw(MAX_COUNTIES)?);
    let mut event_posted = [false; MAX_COUNTIES];
    for slot in event_posted.iter_mut() {
        *slot = input.bool()?;
    }

    let last_report = match input.option(decode_report)? {
        None => None,
        Some(report) => Some(report?),
    };
    let campaign = decode_campaign(input)?;
    let type_byte = input.u8()?;
    let game_type = crate::victory::GameType::from_value(type_byte)
        .ok_or_else(|| bad_count(input, type_byte as usize, "game type"))?;
    let messages = decode_messages(input)?;
    let mut battle = input
        .option(crate::battlefield::LiveBattle::decode)?
        .map(Box::new);
    if let Some(b) = battle.as_mut() {
        b.runner.ai.quirks = kingdom.options.quirks;
    }
    let owners = input.seq(|r| {
        let realm = r.u8()?;
        let mut id = [0u8; 16];
        id.copy_from_slice(r.raw(16)?);
        Ok((realm, crate::net::InstallId(id)))
    })?;
    // C320: a version-12 save holds no view; the map stays where it is, or opens on the player's county.
    let (map_near_view, far) = match version {
        ..=12 => (None, false),
        _ => (input.option(|r| Ok((r.i32()?, r.i32()?)))?, input.bool()?),
    };

    Ok(Game {
        kingdom,
        battle_master: crate::screens::ratings::BattleMaster::default(),
        messages,
        multiplayer: false,
        game_type,
        seats: Vec::new(),
        owners,
        leaving: None,
        map_import: Default::default(),
        season_save: None, after_battle: Default::default(), unsaved: false,
        shift_held: false,
        ctrl_held: false,
        net: Default::default(),
        updates: Default::default(),
        ai_granted: false,
        player,
        // This comment used to read *"The original saves from the campaign map
        // and nowhere else"*, which is **false**. `Screen_FrameInput`'s `0x29`
        // arm opens with `Menu_OpenDropdown(&g_menuBarItems, 3)` and
        // `Menu_SaveGame` (`0x00433F49`) does not test `g_battlePhase`, so the
        // original saves from the **battlefield** as readily as from the map —
        // its `.sav` is a memory dump and the battle goes into it with
        // everything else. `Screen_FrameInput` even *exempts* screens `0x35` and
        // `0x36` from its multiplayer force-close while `g_battlePhase != 0`,
        // which is the save box being deliberately kept alive in a battle.
        //
        // **[V]**
        field_policy: crate::engagement::Answer::Decline,
        turn: None,
        levy: crate::game::LevyOrder::default(),
        battle,
        begin_move_order: None,
        siege_ask: None,
        map_zoom_far: far,
        map_click_latch: false,
        loaded_view: map_near_view,
        loaded_far: far,
        loaded_far_view: None,
        map_near_view,
        turn_clock,
        unit_frames: crate::game::UnitFrames::default(),
        map_slot: map_slot as usize,
        custom_map,
        realm_colour,
        player_names,
        selected,
        season: Default::default(),
        event_posted,
        anchor_x,
        anchor_y,
        gold_last,
        last_report,
        turns_played,
        campaign,
        prefs: crate::game::Prefs::default(),
        debug_keys: Default::default(),
        presentation_quirks: crate::game::Quirks::default(),
        tips: crate::tip::Tips::new(),
        chosen_gold: 0,
        films: crate::movie::Reel::default(),
        pace: Default::default(),
        pulses: Default::default(),
        scroll_dir: None,
        nobles_category: 0,
        nobles_spoken: 0,
        music_cues: 0,
        march_sweeps: 0, march_stops: Vec::new(),
        worlds: 0,
        battle_music: Default::default(),
        battle_music_loaded: false,
        spoken: (0, ""),
    })
}

fn bad_count(input: &Reader<'_>, found: usize, expected: &'static str) -> LoadError {
    LoadError::Malformed(CodecError::BadTag {
        tag: found.min(255) as u8,
        expected,
        at: input.position(),
    })
}


pub(crate) fn encode_report(out: &mut Canonical, report: &SeasonReport) {
    out.seq(&report.passes, |o, pass| o.u32(pass.order() as u32));
    out.seq(&report.messages, encode_message);
    out.bytes(&report.revolts);
}

pub(crate) fn decode_report(input: &mut Reader<'_>) -> Result<Result<SeasonReport, LoadError>, CodecError> {
    let passes = input.seq(|r| {
        let index = r.u32()?;
        Ok(SEASON_PIPELINE.get(index as usize).copied().ok_or(LoadError::BadPass(index)))
    })?;
    let mut collected: Vec<Pass> = Vec::with_capacity(passes.len());
    for pass in passes {
        match pass {
            Ok(p) => collected.push(p),
            Err(e) => return Ok(Err(e)),
        }
    }
    let messages = input.seq(decode_message)?;
    let mut kept: Vec<Message> = Vec::with_capacity(messages.len());
    for message in messages {
        match message {
            Ok(m) => kept.push(m),
            Err(e) => return Ok(Err(e)),
        }
    }
    let revolts = input.bytes()?.to_vec();
    Ok(Ok(SeasonReport { passes: collected, messages: kept, revolts, sorties: Vec::new(), notices: Vec::new() }))
}

fn encode_message(out: &mut Canonical, message: &Message) {
    match *message {
        Message::UnrestWarning { county } => {
            out.u8(1);
            out.u8(county);
        }
        Message::UnrestRising { county, level } => {
            out.u8(2);
            out.u8(county);
            out.u8(level);
        }
        Message::Revolt { county } => {
            out.u8(3);
            out.u8(county);
        }
        Message::Bankrupt { realm, stage, action } => {
            out.u8(4);
            out.u8(realm);
            out.u8(stage);
            out.u8(bankruptcy_tag(action));
        }
        Message::Event { county, kind } => {
            out.u8(5);
            out.u8(county);
            out.u16(kind.id());
        }
        Message::CastleBuilt { county, castle_type } => {
            out.u8(6);
            out.u8(county);
            out.u8(castle_type);
        }
        Message::ArmyStarving { realm, unit, county, stage } => {
            out.u8(7);
            out.u8(realm);
            out.u32(unit as u32);
            out.u8(county);
            out.i32(stage);
        }
        Message::CountySeceded { realm, county } => {
            out.u8(8);
            out.u8(realm);
            out.u8(county);
        }
        Message::LandsDivide { realm, counties } => {
            out.u8(9);
            out.u8(realm);
            out.u8(counties);
        }
        // `Weather_UpdateAll`'s two, `L2.eng` groups 143 and 144.
        Message::Drought { county } => {
            out.u8(10);
            out.u8(county);
        }
        Message::Flooding { county } => {
            out.u8(11);
            out.u8(county);
        }
    }
}

fn decode_message(input: &mut Reader<'_>) -> Result<Result<Message, LoadError>, CodecError> {
    let tag = input.u8()?;
    Ok(match tag {
        1 => Ok(Message::UnrestWarning { county: input.u8()? }),
        2 => Ok(Message::UnrestRising { county: input.u8()?, level: input.u8()? }),
        3 => Ok(Message::Revolt { county: input.u8()? }),
        10 => Ok(Message::Drought { county: input.u8()? }),
        11 => Ok(Message::Flooding { county: input.u8()? }),
        4 => {
            let realm = input.u8()?;
            let stage = input.u8()?;
            let action = input.u8()?;
            match bankruptcy_from_tag(action) {
                Some(action) => Ok(Message::Bankrupt { realm, stage, action }),
                None => Err(LoadError::BadBankruptcy(action)),
            }
        }
        5 => {
            let county = input.u8()?;
            let id = input.u16()?;
            match EventKind::from_id(id) {
                Some(kind) => Ok(Message::Event { county, kind }),
                None => Err(LoadError::BadEvent(id)),
            }
        }
        6 => Ok(Message::CastleBuilt { county: input.u8()?, castle_type: input.u8()? }),
        7 => Ok(Message::ArmyStarving {
            realm: input.u8()?,
            unit: input.u32()? as usize,
            county: input.u8()?,
            stage: input.i32()?,
        }),
        8 => Ok(Message::CountySeceded { realm: input.u8()?, county: input.u8()? }),
        9 => Ok(Message::LandsDivide { realm: input.u8()?, counties: input.u8()? }),
        other => Err(LoadError::BadMessage(other)),
    })
}

fn bankruptcy_tag(action: BankruptcyAction) -> u8 {
    match action {
        BankruptcyAction::None => 0,
        BankruptcyAction::MercenariesDesert => 1,
        BankruptcyAction::Warned => 2,
        BankruptcyAction::Desertion => 3,
        BankruptcyAction::LastWarning => 4,
        BankruptcyAction::Mutiny => 5,
    }
}

fn bankruptcy_from_tag(tag: u8) -> Option<BankruptcyAction> {
    Some(match tag {
        0 => BankruptcyAction::None,
        1 => BankruptcyAction::MercenariesDesert,
        2 => BankruptcyAction::Warned,
        3 => BankruptcyAction::Desertion,
        4 => BankruptcyAction::LastWarning,
        5 => BankruptcyAction::Mutiny,
        _ => return None,
    })
}

