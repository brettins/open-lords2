
use crate::figure::{Figure, Role, State};

fn pair_mut(figs: &mut [Figure], a: usize, b: usize) -> (&mut Figure, &mut Figure) {
    assert_ne!(a, b, "a figure cannot duel itself");
    if a < b {
        let (l, r) = figs.split_at_mut(b);
        (&mut l[a], &mut r[0])
    } else {
        let (l, r) = figs.split_at_mut(a);
        (&mut r[0], &mut l[b])
    }
}

/// Melee_Tick 0x00494908 00490000.c:1801.
pub const MELEE_HITS_PER_MAN: u16 = 100;

pub fn engage(figs: &mut [Figure], a: usize, b: usize) {
    let (fa, fb) = pair_mut(figs, a, b);
    if !fa.is_alive() || !fb.is_alive() {
        return;
    }
    // BattleMan_Step 0x0048F1DD 00480000.c:6474 refuses a mover of troop 10; an engine mover never
    // gets 999 from Cell_TryEnterEngineOrtho 0x00490FA2. The one stepped at may be any troop [V]
    if fa.troop.is_siege() {
        return;
    }
    fa.state = State::Melee;
    fb.state = State::Melee;
    fa.opponent = Some(b);
    fb.opponent = Some(a);
    fa.role = Role::Attacking;
    fb.role = Role::Defending;
    fa.exchange = fa.stats().exchange as i32;
    // BattleMan_Step 0x0048F1DD 00480000.c:6498; b's exchange waits for his turn to attack, 00490000.c:1837 [V] #586
    reset_recovery(fb);
}

/// Melee_ResetRecovery 0x00494DF9 00490000.c:1889: added to what is left, not set [V].
fn reset_recovery(f: &mut Figure) {
    step_recovery(f, f.stats().recovery as i32);
}

/// `meleeRecovery` `+0x17B` is a signed byte and wraps: `mov BYTE PTR` at 0x00494E34 and 0x00494C70, `movsx` at 0x004949D6 [V] B345.
/// [D] ours: a mod's `recovery` too large for that byte is counted whole, or it would be no defence.
fn step_recovery(f: &mut Figure, by: i32) {
    let sum = f.recovery_counter.saturating_add(by);
    let fits = i8::try_from(f.stats().recovery).is_ok();
    f.recovery_counter = if fits { i32::from(sum as i8) } else { sum };
}

/// BattleMan_Step's 999 arm 0x0048F1DD 00480000.c:6476-6498: the mover always, the one stepped at
/// only `if (other.state != 4)` (:6489) [V].
pub fn engage_stepped(figs: &mut [Figure], a: usize, b: usize) {
    if figs[b].state != State::Melee {
        return engage(figs, a, b);
    }
    let (fa, fb) = pair_mut(figs, a, b);
    if !fa.is_alive() || !fb.is_alive() || fa.troop.is_siege() {
        return;
    }
    fa.state = State::Melee;
    fa.opponent = Some(b);
    fa.role = Role::Attacking;
    fa.exchange = fa.stats().exchange as i32;
}

pub fn tick(figs: &mut [Figure], idx: usize) {
    if figs[idx].state != State::Melee {
        return;
    }
    // 0x004831D8 00480000.c:1386-1402: owner 0, state 2 or not state 4 -> state 8 [V]
    let opp = figs[idx].opponent.filter(|&o| o != idx && o < figs.len());
    let Some(opp) = opp.filter(|&o| figs[o].is_alive() && figs[o].state == State::Melee) else {
        figs[idx].state = State::Chasing;
        return;
    };

    let (me, other) = pair_mut(figs, idx, opp);
    let mutual = other.opponent == Some(idx);

    // 00490000.c:1791: `if (scan == cur && other.role == 1) cur.role = 2` [V]
    if mutual && other.role == Role::Attacking {
        me.role = Role::Defending;
    }

    if me.recovery_counter <= 0 {
        // `BattleMan_RecomputeStrength` (`0x00481ABB`, `00480000.c:664`) loads `meleeAttack` by band; `Melee_Tick` adds it, `00490000.c:1798` [V].
        // [D] C404: read at the blow, where the original's is as of his own last tick
        let incoming = other.stats().attack(other.strength_band());
        me.hits = me.hits.saturating_add(incoming);
        // [D] `Melee_Tick` (`0x00494908`, `00490000.c:1795-1799`) writes no `wasHit`; ours does, for a blow that hurts: an engine's is 0
        if incoming > 0 {
            me.was_hit = true;
            me.hit_by = Some(opp);
        }
        // Melee_ResetRecovery 0x00494DF9; no else: only the attacker steps it down, :1832 [V]
        reset_recovery(me);
    }
    // 00490000.c:1801: one `if (99 < me.hits)` a tick, after the attack is added [V]
    // `99 < hits` then `hits -= 100`, a literal: an engine dies here at 100, not its 160 [V]
    if me.troop.is_siege() {
        me.take_hits_at(0, MELEE_HITS_PER_MAN);
    } else {
        me.take_hits(0);
    }

    // Melee_Tick 0x00494908 00490000.c:1817-1825: only cur dies, `state = 2` [V]
    if !me.is_alive() {
        me.state = State::Dead;
        return;
    }

    if me.role == Role::Attacking {
        if !me.blow_used {
            let heavy = me.stats().heavy_blow;
            if heavy > 0 {
                // 00490000.c:1829: `other.hits += heavyBlow`; other's own tick takes the man [V]
                other.hits = other.hits.saturating_add(heavy);
                other.was_hit = true;
                other.hit_by = Some(idx);
            }
            me.blow_used = true;
        }
        step_recovery(other, -1);

        me.exchange -= 1;
        // 00490000.c:1834-1842: swap only if other fights cur, else reset cur's exchange [V]
        if me.exchange < 1 {
            if mutual {
                other.role = Role::Attacking;
                other.exchange = other.stats().exchange as i32;
                me.role = Role::Defending;
            } else {
                me.exchange = me.stats().exchange as i32;
            }
        }
    }

}
