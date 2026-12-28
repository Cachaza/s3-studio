//! The DC feature report contains a ten-byte snapshot header and three labels.
use crate::device::Snapshot;
pub const REPORT: u8 = 0xdc;
pub const LABEL: usize = 16;
pub type Names = [String; 3];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit {
    Rename(String),
    Swap(u8),
    Copy(u8),
    Clear,
    Activate,
}

pub fn label(name: &str) -> &str {
    let name = name.trim();
    let mut end = name.len().min(LABEL);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    name[..end].trim_end()
}

pub fn valid(name: &str) -> bool {
    name.len() <= LABEL && !name.chars().any(char::is_control)
}
pub fn names(page: &[u8; 60]) -> Result<Names, String> {
    let mut names = Names::default();
    for (name, raw) in names.iter_mut().zip(page[10..].as_chunks::<LABEL>().0) {
        let size = raw.iter().position(|&b| b == 0).unwrap_or(LABEL);
        *name = std::str::from_utf8(&raw[..size])
            .map_err(|_| "Invalid receiver name encoding")?
            .to_owned();
        if !valid(name) || raw[size..].iter().any(|&v| v != 0) {
            return Err("Invalid receiver slot name".into());
        }
    }
    Ok(names)
}
#[derive(Clone, Debug)]
pub struct Change {
    pub slot: u8,
    pub edit: Edit,
    pub session: u64,
    pub revision: u32,
}

impl Change {
    pub fn new(s: &Snapshot, slot: u8, edit: Edit) -> Self {
        Self {
            slot,
            edit,
            session: s.session,
            revision: s.revision,
        }
    }
    pub fn prepare(&self, s: &Snapshot) -> Result<([u8; 61], u8, u8, Names), String> {
        if !s.live()
            || s.turbo_caps & 12 != 12
            || s.revision != self.revision
            || s.session != self.session
            || self.slot >= 3
            || s.occupied & (1 << self.slot) == 0
        {
            return Err("The receiver changed. Check the slots and try again.".into());
        }
        let src = self.slot;
        let mut active = s.slot;
        let mut mask = s.occupied;
        let mut names = s.names.clone();
        let mut b = [0; 61];
        b[0] = REPORT;
        b[1] = 1;
        b[3] = src;
        b[7..11].copy_from_slice(&s.revision.to_le_bytes());
        match &self.edit {
            Edit::Rename(name) => {
                if !valid(name) {
                    return Err(format!("Use up to {LABEL} UTF-8 bytes without control characters. This name uses {} bytes.",name.len()));
                }
                b[2] = 1;
                b[11..11 + name.len()].copy_from_slice(name.as_bytes());
                names[src as usize] = name.clone();
            }
            Edit::Swap(to) | Edit::Copy(to) => {
                let to = *to;
                if to >= 3 || src == to {
                    return Err("Choose a different destination.".into());
                }
                b[4] = to;
                if matches!(self.edit, Edit::Copy(_)) {
                    if mask & (1 << to) != 0 {
                        return Err("Choose an empty slot for the copy.".into());
                    }
                    b[2] = 3;
                    names[to as usize] = names[src as usize].clone();
                } else {
                    b[2] = 2;
                    if mask & (1 << to) == 0 {
                        mask &= !(1 << src);
                    }
                    names.swap(src as usize, to as usize);
                    if active == src {
                        active = to;
                    } else if active == to {
                        active = src;
                    }
                }
                mask |= 1 << to;
            }
            Edit::Clear => {
                b[2] = 4;
                mask &= !(1 << src);
                if mask == 0 {
                    return Err("Keep at least one profile on the receiver.".into());
                }
                if active == src {
                    active = mask.trailing_zeros() as u8;
                }
                names[src as usize].clear();
            }
            Edit::Activate => {
                b[2] = 5;
                active = src;
            }
        }
        Ok((b, active, mask, names))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn receiver() -> Snapshot {
        let mut s = Snapshot {
            active: Some(Default::default()),
            turbo_caps: 15,
            occupied: 5,
            revision: 9,
            names: ["First".into(), "".into(), "Last".into()],
            ..Default::default()
        };
        s.data[1] = 1;
        s
    }
    #[test]
    fn changes_preserve_active_content_and_reject_stale_targets() {
        let mut s = receiver();
        let run = |e| Change::new(&s, 0, e).prepare(&s);
        let (b, a, m, n) = run(Edit::Swap(1)).unwrap();
        assert_eq!(&b[..11], &[REPORT, 1, 2, 0, 1, 0, 0, 9, 0, 0, 0]);
        assert_eq!((a, m, n[1].as_str()), (1, 6, "First"));
        assert_eq!(run(Edit::Swap(2)).unwrap().1, 2);
        assert!(run(Edit::Copy(2)).is_err());
        assert_eq!(run(Edit::Copy(1)).unwrap().2, 7);
        assert_eq!(run(Edit::Clear).unwrap().1, 2);
        let c = Change::new(&s, 0, Edit::Clear);
        s.occupied = 1;
        assert!(c.prepare(&s).is_err());
        s.occupied = 5;
        s.session += 1;
        assert!(c.prepare(&s).is_err());
        s.session -= 1;
        s.revision += 1;
        assert!(c.prepare(&s).is_err());
    }
    #[test]
    fn names_respect_utf8_and_page_boundaries() {
        assert_eq!(label("123456789012345😀"), "123456789012345");
        let s = receiver();
        for bad in ["abc\n", "12345678901234567"] {
            assert!(Change::new(&s, 0, Edit::Rename(bad.into()))
                .prepare(&s)
                .is_err());
        }
        let mut page = [0; 60];
        page[42..46].copy_from_slice(b"Play");
        assert_eq!(names(&page).unwrap()[2], "Play");
        page[47] = 1;
        assert!(names(&page).is_err());
    }
}
