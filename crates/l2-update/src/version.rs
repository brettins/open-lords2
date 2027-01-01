use std::fmt;

/// `v0.4.2` or the candidate `v0.4.2-rc.3`. A candidate comes before its release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub number: (u32, u32, u32),
    /// `u32::MAX` for the release itself, so the derived order puts candidates first.
    rc: u32,
}

impl Version {
    /// Any case, with or without the `v`: `build_id::ID` holds the tag in capitals.
    pub fn parse(s: &str) -> Option<Version> {
        let s = s.trim().to_ascii_lowercase();
        let s = s.strip_prefix('v').unwrap_or(&s);
        let (number, rc) = match s.split_once("-rc.") {
            Some((n, rc)) => (n, digits(rc)?),
            None => (s, u32::MAX),
        };
        let mut p = number.split('.').map(digits);
        let v = (p.next()??, p.next()??, p.next()??);
        p.next().is_none().then_some(Version { number: v, rc })
    }

    pub fn is_candidate(&self) -> bool {
        self.rc != u32::MAX
    }
}

fn digits(s: &str) -> Option<u32> {
    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().ok())?
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let (a, b, c) = self.number;
        write!(f, "{a}.{b}.{c}")?;
        if self.is_candidate() { write!(f, "-rc.{}", self.rc) } else { Ok(()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn versions_order_by_number_and_a_candidate_comes_before_its_release() {
        let order = ["0.4.1", "V0.4.2-RC.2", "v0.4.2-rc.10", "v0.4.2", "0.4.10", "0.10.0", "1.0.0"];
        for w in order.windows(2) {
            assert!(v(w[0]) < v(w[1]), "{} < {}", w[0], w[1]);
        }
        assert_eq!(v("V0.4.2-RC.2").to_string(), "0.4.2-rc.2");
    }

    #[test]
    fn a_tag_that_is_not_a_version_is_none() {
        for s in ["nightly", "", "v1.2", "1.2.3.4", "1.2.x", "v0.1.0-pre.7", "1.2.3-rc.", "+1.2.3"] {
            assert_eq!(Version::parse(s), None, "{s}");
        }
    }
}
