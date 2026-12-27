
mod siege_works;
mod melee;
mod castle;


/// The swap arm's guards and the two waits it hands out.
#[cfg(test)]
#[path = "../tests_delay.rs"]
mod tests_delay;
#[cfg(test)]
#[path = "../tests_facing.rs"]
mod tests_facing;
#[cfg(test)]
#[path = "../tests_bow_facing.rs"]
mod tests_bow_facing;

#[cfg(test)]
pub(super) mod tests_wall;
