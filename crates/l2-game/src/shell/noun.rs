//! Indices into `L2.eng` group 8 ([`super::COUNT_NOUN_GROUP`]): each is the singular, the
//! next one the plural. **[V]** against the shipped file's words.

pub const CROWN: usize = 0;
pub const SACK: usize = 2;
pub const ANIMAL: usize = 4;
/// 12/13, 14/15 and 16/17 all read *"Tonne"* / *"Tonnes"*.
pub const IRON: usize = 0x0C;
pub const STONE: usize = 0x0E;
pub const WOOD: usize = 0x10;
/// The six weapons, which `DAT_004D29C8` names by weapon type.
pub const PIKE: usize = 0x12;
pub const BOW: usize = 0x14;
pub const MACE: usize = 0x16;
pub const CROSSBOW: usize = 0x18;
pub const SWORD: usize = 0x1A;
pub const ARMOUR: usize = 0x1C;
/// `Ui_DrawCount(n, job * 2 + 0x1E)` with the original's 1-based job: *"Farmer"* first.
pub const WORKER: usize = 0x20;
pub const WORKER_STRIDE: usize = 2;
pub const BUILDER: usize = 0x26;
/// `Ui_DrawUnitNoun(men, 0x34 + t * 2)`: the seven troop types.
pub const TROOP: usize = 0x34;
pub const SEASON: usize = 0x42;
pub const GRAIN: usize = 0x44;
pub const COW: usize = 0x46;
pub const TOTAL_MEN: usize = 0x48;
