
pub const FACINGS: usize = 8;

pub const FACING_DELTA: [(i32, i32); 8] =
    [(0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1)];

pub fn facing_from_delta(dx: i32, dy: i32) -> Option<u8> {
    if dx == 0 && dy == 0 {
        return None;
    }
    let sx = dx.signum();
    let sy = dy.signum();
    let (ux, uy) = if dx.abs() > 2 * dy.abs() {
        (sx, 0)
    } else if dy.abs() > 2 * dx.abs() {
        (0, sy)
    } else {
        (sx, sy)
    };
    FACING_DELTA.iter().position(|&d| d == (ux, uy)).map(|i| i as u8)
}

/// `Dir_FromDeltaOctant` (`0x0046F525`, `00460000.c:9223`): an axis when `|major| >= 3|minor|`, else the diagonal; 0 for no delta [V].
pub fn facing_octant(dx: i32, dy: i32) -> u8 {
    let (ux, uy) = if dx.abs() >= 3 * dy.abs() {
        (dx.signum(), 0)
    } else if 3 * dx.abs() <= dy.abs() {
        (0, dy.signum())
    } else {
        (dx.signum(), dy.signum())
    };
    FACING_DELTA.iter().position(|&d| d == (ux, uy)).map_or(0, |i| i as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ablation, run: `>=` to `>` in `facing_octant`; (3, 1) turns diagonal.
    /// The 3:1 cone is wider than `facing_from_delta`'s 2:1 one, so (5, 2) is a diagonal here and an axis there.
    #[test]
    fn the_octant_snaps_at_three_to_one() {
        assert_eq!(facing_octant(3, 1), 2);
        assert_eq!(facing_octant(5, 2), 3);
        assert_eq!(facing_from_delta(5, 2), Some(2));
        assert_eq!(facing_octant(2, 1), 3);
        assert_eq!(facing_octant(-1, -3), 0);
        assert_eq!(facing_octant(0, 0), 0);
    }

    #[test]
    fn facings_and_deltas_are_inverse() {
        for (i, (dx, dy)) in FACING_DELTA.iter().enumerate() {
            assert_eq!(facing_from_delta(*dx, *dy), Some(i as u8), "facing {i}");
        }
        assert_eq!(facing_from_delta(0, 0), None);
        assert_eq!(facing_from_delta(10, 1), Some(2), "mostly east");
        assert_eq!(facing_from_delta(10, 9), Some(3), "south-east");
        assert_eq!(facing_from_delta(-1, -10), Some(0), "mostly north");
    }
}
