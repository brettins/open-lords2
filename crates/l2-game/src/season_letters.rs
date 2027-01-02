//! `Season_Advance` (`0x00448440`): the letters its passes enqueue, onto this peer's ring.
//! `Wages_PayAll` (`0x004ACBD4`), `Army_Starve` (`0x004ACE5E`), `Weather_UpdateAll`
//! (`0x00449889`), `Unrest_UpdateAll` (`0x0044AA41`), `Territory_SecedeMinorBlocks`
//! (`0x0044AE51`), `Castle_BuildTick` (`0x004508DE`). #257.

use l2_kingdom::report::{Notice, Reader, SeasonReport};

use crate::game::Game;
use crate::message::{about_a_county, name_the_county, scroll, Record, SeasonLetters};

/// `Msg_Enqueue(0, to, group, variant, category, county, spare, 0)` (`0x00472BC5`) as `player`'s peer
/// sees the call: `None` where the site's own `g_localPlayer` test skips it.
pub fn record(n: &Notice, player: u8) -> Option<Record> {
    let to = match n.reader {
        Reader::Realm(realm) => realm,
        Reader::LocalIs(realm) if realm == player => player,
        Reader::LocalIsNot(realm) if realm != player => player,
        _ => return None,
    };
    Some(Record {
        to,
        from: 0,
        group: n.group,
        variant: n.variant.into(),
        category: n.category,
        county: n.county,
        spare: n.spare,
        payload: 0,
    })
}

/// The season's notices in the order the passes made them; `enqueue` drops another realm's.
/// Not called for a new game: `Game_NewGame` (`0x00497CED`) runs `Msg_Reset` after its
/// `Season_Advance`, `00490000.c:3384-3387` `[V]`.
/// [D] C451: with `season_scroll`, two letters or more about the seat's counties become one scroll in the
/// first one's place, and a letter alone names its county.
pub fn post(game: &mut Game, report: &SeasonReport) {
    let player = game.player;
    // [D] C451: last season's scroll, open or waiting, goes with its season.
    game.messages.drop_season_scroll();
    game.season = SeasonLetters::of(report, player, &game.kingdom.counties);
    let named = game.prefs.season_scroll;
    let as_one = named && game.season.letters.len() > 1;
    let mut due = as_one;
    for n in &report.notices {
        let Some(r) = record(n, player).filter(|r| r.to == 0 || r.to == player) else { continue };
        if !(named && about_a_county(n)) {
            game.messages.enqueue(r, player);
        } else if !as_one {
            game.messages.enqueue(name_the_county(r, n.about), player);
        } else if std::mem::take(&mut due) {
            game.messages.enqueue(scroll(player), player);
        }
    }
    if due {
        game.messages.enqueue(scroll(player), player);
    }
}

/// Our transcription of every group [`post`] can put on the ring (CLAUDE.md rule 6);
/// `tests/season_letters` holds it against the install's `L2.eng`.
pub const TEXT: &[(u16, &[&str])] = &[
    (
        127,
        &[
            "FREE",
            "Deeming itself too far from the heart of your empire, this county has declared independence and thrown out your officials.",
        ],
    ),
    (
        128,
        &[
            "Your lands divide.",
            "Many of your people, concerned that they are not part of your main empire, have cast off your yoke of tyranny and decided to manage their lands themselves.",
        ],
    ),
    (
        143,
        &["Drought.", "The long spell of hot weather in the county is causing fires. You have just lost a field."],
    ),
    (
        144,
        &["Flooding.", "Heavy rains turn into a deluge and a field is lost as swelling rivers burst their banks."],
    ),
    (
        146,
        &[
            "Uncertain times.",
            "Your serfs are unhappy. No talk of trouble has yet been heard, but the people of this shire could do with some encouragement.",
        ],
    ),
    (
        150,
        &[
            "Murmurs of unrest.",
            "There has been a little talk about the way you are ruling this shire. The people are not happy with your governance.",
        ],
    ),
    (
        151,
        &[
            "Trouble in the county.",
            "The recent rumours of discontent in the county are proving well-founded. Mobs are forming, and there is a lot of dangerous talk.",
        ],
    ),
    (
        152,
        &[
            "Uproar in the shire.",
            "The mobs are on the move, my Lord. We are on the point of anarchy! Something must be done about this situation - Now!.",
        ],
    ),
    (
        153,
        &[
            "Revolution in your lands.",
            "The people, angry with the way you have mismanaged their lives, have taken up arms. At this very moment they are rampaging across what were once your lands.",
        ],
    ),
    (
        160,
        &[
            "Mercenaries desert!",
            "You have insufficient crowns in your treasury to pay for the services of all of your troops. The mercenaries promptly deserted, in search of a more reliable employer.",
        ],
    ),
    (
        163,
        &[
            "Castle complete",
            "Building work on a castle in this county has been completed.",
            "The addition of this castle will boost the county's tax revenues.",
            "This stronger castle will increase the county's tax revenues.",
            "This lesser castle will reduce the tax collected in the county.",
            " troops assigned as a garrison.",
            " extra troops sent to castle.",
            "This bastion has been repaired and now stands ready to protect you from your enemies.",
        ],
    ),
    (
        270,
        &[
            "Unpaid troops.",
            "You do not have enough crowns to pay all of your soldiers. Be warned, your men will not tolerate this situation for long!",
        ],
    ),
    (
        271,
        &[
            "Mutinous troops.",
            "Your captains report that it has been over a year since your men received any wages. They say that the men will revolt next season.",
        ],
    ),
    (
        272,
        &[
            "Mutiny!!!.",
            "Furious at their ill treatment, all your troops have deserted. All your armies are disbanded. You are wide open to attack.",
        ],
    ),
    (
        273,
        &[
            "FREE",
            "Our spies report great news, my Lord. This noble's troops, unpaid for months, have mutinied, leaving said noble in a vulnerable position!",
        ],
    ),
    (
        278,
        &[
            "Unfed troops.",
            "Your men in this county have not been able to provision themselves adequately this season.",
        ],
    ),
    (
        279,
        &[
            "Starving troops.",
            "Your captains report that your soldiers in this county are diseased through lack of nourishment. If they do not find food soon, they will surely perish.",
        ],
    ),
    (
        280,
        &[
            "Army perishes.",
            "An army in this county has dissolved, due to hunger. You must station your troops in a county with sufficient food resources.",
        ],
    ),
    (
        287,
        &[
            "Angry troops.",
            "You still have not payed your soldiers. Your captains report that your armies are losing men.",
        ],
    ),
];
