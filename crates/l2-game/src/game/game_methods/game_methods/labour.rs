#![allow(unused_imports)]
use super::*;

impl Game {
    /// `Labour_Move` (`0x00439B52`), and its caller `FUN_004399B0` which is
    /// where the arithmetic is:
    ///
    /// ```c
    /// workers = selectedIcons * county[+0xB8];
    /// if (labour[from] < workers) workers = labour[from];
    /// labour[to] += workers; labour[from] -= workers;
    /// ```
    ///
    /// Everything after the arithmetic is `Labour_Move`'s and lives in
    /// [`l2_kingdom::Kingdom::move_labour`]: the drop switches the destination
    /// industry on, the forecasts are recomputed, and the county's shares are
    /// rewritten from where people ended up — which is what keeps the drag
    /// from being undone by the season's `Labour_Allocate`. This used to say
    /// *"ours runs those at end of turn"*; it ran none of them, and three
    /// player reports were that sentence (`docs/decisions.md` C180).
    pub fn move_labour(&mut self, id: u8, from: usize, to: usize, icons: i32) -> i32 {
        let band = self.kingdom.counties.get(id as usize).map_or(0, |c| c.pop_band);
        self.move_workers(id, from, to, icons.saturating_mul(band))
    }

    /// `Labour_Move` itself takes a worker count; it is `Village_Drop` that
    /// multiplies by `popBand` and clamps. The double click
    /// (`Village_BalanceJob`, `0x00439F6A`) does not go through icons at all —
    /// it moves exactly the shortfall or exactly the surplus — so the two
    /// callers need the two shapes, and [`Game::move_labour`] is now this
    /// function with the icon arithmetic in front of it.
    pub fn move_workers(&mut self, id: u8, from: usize, to: usize, workers: i32) -> i32 {
        if !self.is_players(id) || from == to || workers <= 0 {
            return 0;
        }
        let c = &self.kingdom.counties[id as usize];
        let (Some(&held), true) = (c.labour.get(from), to < c.labour.len()) else {
            return 0;
        };
        let workers = workers.min(held).max(0);
        self.kingdom.move_labour(id as usize, from, to, workers)
    }

    /// **The double click on the village: balance one job against the idle
    /// pool.** `Village_BalanceJob` (`0x00439F6A`), given a *cluster*.
    pub fn balance_labour(&mut self, id: u8, cluster: usize, fill: bool) -> i32 {
        let Some(c) = self.kingdom.counties.get(id as usize) else { return 0 };
        let slot = l2_view::village::slot_for_cluster(
            cluster,
            c.industry[3].has_resource,
            c.industry[1].has_resource,
        );
        let wanted = c.labour_wanted[slot];
        let useful = c.labour_useful[slot];
        let workers = c.labour[slot];
        let short = if wanted < 1 { 0 } else { wanted - workers };
        let surplus = if useful < LABOUR_CEILING_IGNORED { workers - useful } else { 0 };
        let idle = c.labour[JOB_IDLE_TOWNSFOLK];

        if short < 1 || !fill {
            if surplus < 1 {
                return 0;
            }
            self.move_workers(id, slot, JOB_IDLE_TOWNSFOLK, surplus)
        } else {
            if idle == 0 {
                return 0;
            }
            self.move_workers(id, JOB_IDLE_TOWNSFOLK, slot, idle.min(short))
        }
    }

    /// **A double click on the idle townsfolk themselves: put everybody to
    /// work.** `Village_BalanceAll` (`0x00439EDB`)'s cluster-6 branch.
    pub fn balance_all_labour(&mut self, id: u8) -> i32 {
        let clusters = l2_view::village::CLUSTER_TO_SLOT_BALANCE.len();
        let mut moved = 0;
        for fill in [false, true] {
            for cluster in 0..clusters {
                moved += self.balance_labour(id, cluster, fill);
            }
        }
        moved
    }
}
