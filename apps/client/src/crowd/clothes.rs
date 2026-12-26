//! What people wear and look like in each country. A design is a cut of clothes, and
//! the colours come from here. Whole classes and offices dress alike, so together with
//! [who is out](super::habits) they tell where you are.
use super::Colours;
use crate::{models::Country, people::Person};

const SKIN: &[u32] = &[
    0xdfb595, 0xd9ac8a, 0xd3a380, 0xcc9a75, 0xc18d68, 0xb37c58, 0x9f6b49, 0x7a4e35,
];
const HAIR: &[u32] = &[
    0x15110f, 0x15110f, 0x1b1512, 0x1d1613, 0x241a15, 0x2f211a, 0x48301f, 0x6b4527,
];
const GREY: &[u32] = &[0xb9b6b0, 0xa19d97, 0xd2cfc9, 0x86827c, 0x57524d];
const DENIM: &[u32] = &[
    0x2c3e5a, 0x3a5072, 0x223046, 0x5b7391, 0x1f2125, 0x2a2c31, 0x8a7a61, 0x6d6a5e, 0x4b5144,
];
const SUITS: &[u32] = &[0x232a38, 0x2b2e34, 0x1a1b1f, 0x3a3f49, 0x4a4440, 0x2c3b52];

impl Person {
    /// The colours of the top and of the trousers or skirt, where a country has none
    /// of its own.
    fn usual(self) -> (&'static [u32], &'static [u32]) {
        const MUTED: &[u32] = &[0x26282d, 0x3a3a3c, 0x4d4a44, 0x2c3a4c, 0x5a5148];
        match self {
            Self::Student => (
                &[
                    0x8f9499, 0x2b2d31, 0x3c5a45, 0x7d2b32, 0x31476b, 0xe2dfd6, 0xc98a2f,
                ],
                DENIM,
            ),
            Self::Clerk => (SUITS, SUITS),
            Self::Casual => (
                &[
                    0xf1efe9, 0xf1efe9, 0x202225, 0x2f4b73, 0x9aa7a0, 0xb8473d, 0xd8b25a, 0x5b7f6c,
                ],
                DENIM,
            ),
            Self::Engineer => (
                &[0xdfe7ef, 0xf0efe9, 0xb7c9dd, 0x7f96b3, 0xd9cdbd, 0x54606e],
                &[0x2a2f3a, 0x35373b, 0x6f6452, 0x44474b, 0x23262c],
            ),
            Self::Puffer => (
                &[0x1f2226, 0x2c4a6e, 0xb5402f, 0x4d5b43, 0xc9932e, 0x74787c],
                DENIM,
            ),
            Self::Builder => (
                &[0x4a5562, 0x2d3c55, 0x6b6a64],
                &[0x33415a, 0x55524a, 0x2b2e33],
            ),
            Self::Grandfather => (
                &[0x6d5c48, 0x5b6350, 0x7a7468, 0x4a4f5b, 0x7c4238],
                &[0x4d4a44, 0x3a3b3d, 0x6c6252],
            ),
            Self::Dress => (
                &[
                    0xf0ead9, 0xc8574e, 0xe9b9b2, 0x6f93b6, 0x4f7a63, 0xe2bf57, 0x2f3b57,
                ],
                MUTED,
            ),
            Self::Manager => (
                &[0x23262d, 0xd9cfbf, 0x6b7382, 0x7a3b42, 0x32435e, 0xe9e5db],
                &[0x1e2025, 0x2c3140, 0x4a443f],
            ),
            Self::Trench => (
                &[0xc7a878, 0xc7a878, 0x8a6e4d, 0x2b3142, 0xa9a49a, 0x5e2f33],
                &[0x1f2024, 0x2c3a4c, 0xe5e0d5],
            ),
            Self::Jumper => (
                &[0xece5d8, 0xe3b7b0, 0x9db4a3, 0xb7a6cf, 0xd99a4e, 0x7b8fa8],
                &[0x2b3448, 0x6d5648, 0x9c9282, 0x33483d, 0xcfc5b2],
            ),
            Self::Runner => (
                &[0xe56f61, 0x47b0a5, 0xf0efe9, 0x7a69b8, 0x2f6fb0, 0xf0c23c],
                &[0x1c1d21, 0x23283a, 0x44474d],
            ),
            Self::Gardener => (
                &[0xf3f0e8, 0xe7c9a7, 0xa9c3cf, 0xd78a7e, 0xcfd3a8],
                &[0xe4dccb, 0x7f8f7a, 0x4a5a74, 0xb08a62],
            ),
            Self::Grandmother => (
                &[0x8d2f45, 0x5c3d6e, 0x2f6d6a, 0xb4574a, 0x3d4a77, 0x9b6a8a],
                MUTED,
            ),
            Self::Schoolgirl => (
                &[0xf3f1eb, 0xf3f1eb, 0xf2d9dc],
                &[0x27324d, 0x7a2a33, 0x3b5a4a],
            ),
            Self::Schoolboy => (
                &[0x4f9bd0, 0xe2574c, 0xf1efe9, 0x57a56c, 0xf0b73a],
                &[0x27324d, 0x7c6b50, 0x3f4247],
            ),
        }
    }

    /// The tops that a country has colours of its own for.
    fn tops(self, country: Country) -> Option<&'static [u32]> {
        use Country::*;
        Some(match (self, country) {
            // Dark suits for everyone.
            (Self::Clerk, Japan) => &[0x1a1b1f, 0x1a1b1f, 0x1f2430, 0x232a38, 0x2b2e34],
            (Self::Clerk, Korea) => &[0x24324e, 0x2b2e34, 0x4b4f57, 0x1d2027, 0x5b5348],
            (Self::Clerk, Singapore) => &[0x3a4a66, 0x5a6470, 0x2b2e34, 0x7a7468],
            (Self::Casual, China) => &[
                0xf1efe9, 0xc23b34, 0x2f4b73, 0xe0b040, 0x3f7d5a, 0x202225, 0x5f8fc0,
            ],
            (Self::Casual, Japan) => &[
                0xf1efe9, 0xd8d0c0, 0x2c3a4c, 0x6d7568, 0x202225, 0x9aa7a0, 0xa9714e,
            ],
            (Self::Casual, Korea) => &[
                0xf1efe9, 0xf1efe9, 0x17181b, 0x17181b, 0x8f9499, 0xcfc8ba, 0x2c3a4c,
            ],
            (Self::Casual, Singapore) => &[
                0xf1efe9, 0xd9483b, 0x2f9c95, 0xf0c23c, 0x3f7fc4, 0x202225, 0xe88a5a,
            ],
            (Self::Engineer, Japan) => &[0xf0efe9, 0xf0efe9, 0xdfe7ef, 0xb7c9dd, 0xcfcac0],
            (Self::Engineer, Singapore) => {
                &[0xf0efe9, 0xb7c9dd, 0x9cc3d9, 0xd9b8bd, 0x7f96b3, 0xcfd9c4]
            }
            (Self::Puffer, China) => &[0xb5402f, 0x1f2226, 0x2c4a6e, 0xc9932e, 0x8d3a5a, 0x3c7a68],
            (Self::Puffer, Japan) => &[0x2b2d31, 0x4d5b43, 0x7b5a3c, 0x2c4a6e, 0xb9ac94],
            // Long and black, winter after winter.
            (Self::Puffer, Korea) => &[0x17181b, 0x17181b, 0x17181b, 0xe6e1d6, 0x5d6068],
            (Self::Trench, Korea) => &[0xc7a878, 0x33353a, 0xe2d8c6, 0x8a8178, 0x1d1f24],
            (Self::Student, Korea) => &[0x17181b, 0x8f9499, 0xe2dfd6, 0x2b2d31, 0x6f7f9a],
            (Self::Student, Singapore) => &[0x8f9499, 0x31476b, 0xe2dfd6, 0x3f8f8a],
            (Self::Jumper, Japan) => &[0xece5d8, 0xb9ac94, 0x8f9a86, 0x8a5f4a, 0x5a6576],
            (Self::Jumper, Korea) => &[0xf3efe6, 0xe3c4c9, 0xb9c7dd, 0xcfc8ba, 0x2b2d31],
            (Self::Dress, Japan) => &[0xf0ead9, 0xc9d3d6, 0x8fa3b8, 0xd9c2b4, 0x4a5568],
            (Self::Dress, Singapore) => &[
                0xf0ead9, 0xe0564a, 0x2f9c95, 0xf0b73a, 0x5b82c9, 0xd9709a, 0x4f9a5f,
            ],
            (Self::Grandmother, China) => &[0xa3262f, 0x7c2440, 0x3d4a77, 0x5c3d6e, 0xb4574a],
            (Self::Grandmother, Japan) => &[0x7d7486, 0x8a7a6a, 0x5f6e78, 0x9a7a80, 0x6d7568],
            (Self::Grandmother, Korea) => &[0xb0357a, 0x7a3a94, 0x2f7f7a, 0xc8574e, 0x4a4fa0],
            // Track suits in the colours of the school, sailor suits, blazers and shirts.
            (Self::Schoolgirl, China) => &[0xf3f1eb, 0x3a78b8, 0x3a78b8],
            (Self::Schoolgirl, Japan) => &[0xf3f1eb, 0x232b42],
            (Self::Schoolgirl, Korea) => &[0xf3f1eb, 0x9a9da3, 0x2c3350],
            (Self::Schoolgirl, Singapore) => &[0xf3f1eb],
            (Self::Schoolboy, China) => &[0x3a78b8, 0x3a78b8, 0x3f8f62, 0xc8433c],
            (Self::Schoolboy, Japan) => &[0xf1efe9, 0x232b42],
            (Self::Schoolboy, Korea) => &[0xf1efe9, 0x9fb4cf, 0x2c3350],
            (Self::Schoolboy, Singapore) => &[0xf3f1eb],
            _ => return None,
        })
    }

    /// The trousers and skirts that a country has colours of its own for.
    fn bottoms(self, country: Country) -> Option<&'static [u32]> {
        use Country::*;
        Some(match (self, country) {
            (Self::Jumper, Korea) => &[0x2b2d31, 0x8f9499, 0x2b3448, 0xcfc5b2],
            (Self::Schoolgirl, China) => &[0x2f5f9e, 0x27324d],
            (Self::Schoolgirl, Japan) => &[0x1f2740],
            (Self::Schoolgirl, Korea) => &[0x6a2832, 0x2c3350, 0x55585f],
            (Self::Schoolgirl, Singapore) => &[0x2a4f8f, 0x2f6b4f, 0x7a2a33, 0x2d8a9c],
            (Self::Schoolboy, China) => &[0x27324d, 0x2f5f9e],
            (Self::Schoolboy, Japan) => &[0x1f2740],
            (Self::Schoolboy, Korea) => &[0x3c4250, 0x2c3350],
            (Self::Schoolboy, Singapore) => &[0x2a4f8f, 0x2f6b4f, 0xc4b189, 0x2d8a9c],
            _ => return None,
        })
    }

    /// The colours of the top and of the trousers or skirt.
    pub(super) fn cloth(self, country: Country) -> (&'static [u32], &'static [u32]) {
        let (tops, bottoms) = self.usual();
        let own = (self.tops(country), self.bottoms(country));
        (own.0.unwrap_or(tops), own.1.unwrap_or(bottoms))
    }

    pub(super) fn colours(self, country: Country, own: u64) -> Colours {
        let one = |list: &[u32], shift: u32| list[(own >> shift) as usize % 251 % list.len()];
        let (tops, bottoms) = self.cloth(country);
        let old = matches!(self, Self::Grandfather | Self::Grandmother);
        let top = one(tops, 24);
        let (a, b) = (own >> 8 & 7, own >> 11 & 7);
        Colours {
            // People from many places live in Singapore. Elsewhere most are fair, and
            // a few are not.
            skin: SKIN[if country == Country::Singapore {
                a
            } else {
                a.min(b)
            } as usize],
            hair: one(if old { GREY } else { hair(country) }, 16),
            top,
            // A suit is of one cloth.
            bottom: if self == Self::Clerk {
                top
            } else {
                one(bottoms, 32)
            },
        }
    }
}

/// Many dye it brown in Japan and South Korea.
fn hair(country: Country) -> &'static [u32] {
    match country {
        Country::Japan | Country::Korea => HAIR,
        Country::China | Country::Singapore => &HAIR[..6],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_country_dresses_in_its_own_way() {
        for (i, a) in Country::ALL.into_iter().enumerate() {
            for b in Country::ALL.into_iter().skip(i + 1) {
                let other = |p: &Person| p.cloth(a) != p.cloth(b);
                let count = Person::ALL.iter().filter(|p| other(p)).count();
                assert!(count >= 6, "{a:?} and {b:?} differ in {count}");
                assert!(other(&Person::Schoolgirl) && other(&Person::Schoolboy));
            }
        }
    }

    #[test]
    fn singapore_has_people_from_many_places() {
        let skins = |country| {
            let all = (0..2_000).map(crate::traffic::scramble);
            let dark = all.filter(|&own| {
                let skin = Person::Casual.colours(country, own).skin;
                SKIN[5..].contains(&skin)
            });
            dark.count()
        };
        assert!(skins(Country::Singapore) > 2 * skins(Country::Korea));
        let hair: HashSet<_> = hair(Country::China).iter().collect();
        assert!(hair.len() > 3);
    }
}
