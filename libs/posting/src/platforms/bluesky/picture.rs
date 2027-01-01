//! A picture on its way to Bluesky, which publishes the file just as it gets it and leaves it to
//! apps to clean it. A camera writes more into a photo than what is seen, such as where it was
//! taken, so that has to go first.

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
/// What stays of what programs add to a PNG and to a JPEG. Without these the colours would be wrong.
const COLOURS: [&[u8]; 6] = [b"tRNS", b"gAMA", b"cHRM", b"sRGB", b"iCCP", b"cICP"];
const NEEDED: [(u8, &[u8]); 3] = [
    (0xE0, b"JFIF\0"),
    (0xE2, b"ICC_PROFILE\0"),
    (0xEE, b"Adobe"),
];

/// The picture without anything else. It looks the same, because how it's turned stays too.
/// Answers with nothing for a file that no viewer could show.
pub fn alone(bytes: &[u8]) -> Option<Vec<u8>> {
    match bytes.strip_prefix(PNG) {
        Some(chunks) => png(chunks),
        None => jpeg(bytes),
    }
}

/// How wide and high it is when it's seen. A phone saves an upright photo lying on its side.
pub fn size(bytes: &[u8]) -> Option<(usize, usize)> {
    let mut lies = false;
    let (wide, high) = match bytes.strip_prefix(PNG) {
        Some(chunks) => {
            let on_its_side = |(kind, chunk): (&[u8], &[u8])| {
                kind == b"eXIf" && turn(&chunk[8..]).is_some_and(|t| t > 4)
            };
            lies = Chunks(chunks).any(on_its_side);
            (number(chunks, 8, 4)?, number(chunks, 12, 4)?)
        }
        None => Parts(bytes).find_map(|(marker, part)| {
            match marker {
                0xE1 => lies |= turn(&part[4..]).is_some_and(|t| t > 4),
                0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => {
                    return Some((number(part, 7, 2)?, number(part, 5, 2)?));
                }
                _ => {}
            }
            None
        })?,
    };
    let seen = if lies { (high, wide) } else { (wide, high) };
    (wide > 0 && high > 0).then_some(seen)
}

/// Its highest digit first, as pictures write their numbers.
fn number(bytes: &[u8], at: usize, len: usize) -> Option<usize> {
    let digits = bytes.get(at..at + len)?.iter();
    Some(digits.fold(0, |n, b| n << 8 | usize::from(*b)))
}

fn png(chunks: &[u8]) -> Option<Vec<u8>> {
    let mut out = PNG.to_vec();
    let mut whole = false;
    for (kind, chunk) in Chunks(chunks) {
        // A capital in front means that nobody can show the picture without it.
        if kind[0].is_ascii_uppercase() || COLOURS.contains(&kind) {
            out.extend(chunk);
        } else if kind == b"eXIf"
            && let Some(turn) = turn(&chunk[8..])
        {
            let inside = [b"eXIf", &only(turn)[..]].concat();
            out.extend((inside.len() as u32 - 4).to_be_bytes());
            out.extend(&inside);
            out.extend(sum(&inside).to_be_bytes());
        }
        whole |= kind == b"IEND";
    }
    whole.then_some(out)
}

/// The chunks of a PNG, each with its kind. Whatever follows the last one isn't a part of it.
struct Chunks<'a>(&'a [u8]);

impl<'a> Iterator for Chunks<'a> {
    type Item = (&'a [u8], &'a [u8]);

    fn next(&mut self) -> Option<Self::Item> {
        let kind = self.0.get(4..8)?;
        // Its length, its kind and a check sum stand around what is in it.
        let (chunk, rest) = self.0.split_at_checked(number(self.0, 0, 4)? + 12)?;
        self.0 = if kind == b"IEND" { &[] } else { rest };
        Some((kind, chunk))
    }
}

/// The check sum of a chunk, over its kind and what is in it.
fn sum(bytes: &[u8]) -> u32 {
    let bit = |s: u32, _| (s >> 1) ^ ((s & 1) * 0xEDB8_8320);
    !bytes
        .iter()
        .fold(!0, |s, b| (0..8).fold(s ^ u32::from(*b), bit))
}

fn jpeg(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut shows = false;
    for (marker, part) in Parts(bytes) {
        let inside = part.get(4..).unwrap_or_default();
        let added = matches!(marker, 0xE0..=0xEF | 0xFE);
        let needed = |(m, name): &(u8, &[u8])| marker == *m && inside.starts_with(name);
        if !added || NEEDED.iter().any(needed) {
            out.extend(part);
        } else if marker == 0xE1
            && let Some(turn) = turn(inside)
        {
            out.extend(b"\xff\xe1\0\x22Exif\0\0");
            out.extend(only(turn));
        }
        shows |= marker == 0xDA;
    }
    shows.then_some(out)
}

/// The parts of a JPEG, each with the marker in front that says what it is. The picture itself
/// stands behind DA, up to the next marker. Whatever follows its end isn't a part of it.
struct Parts<'a>(&'a [u8]);

impl<'a> Iterator for Parts<'a> {
    type Item = (u8, &'a [u8]);

    fn next(&mut self) -> Option<Self::Item> {
        // A viewer skips whatever stands in front of a marker, so that can't break the picture.
        let begins = |b: &[u8]| b[0] == 0xFF && !matches!(b[1], 0 | 0xFF);
        let from = &self.0[self.0.windows(2).position(begins)?..];
        let marker = from[1];
        let mut end = 2;
        if !matches!(marker, 0x01 | 0xD0..=0xD9) {
            end += number(from, 2, 2).filter(|len| *len >= 2)?;
        }
        if marker == 0xDA {
            let next = |b: &[u8]| b[0] == 0xFF && !matches!(b[1], 0 | 0xD0..=0xD7 | 0xFF);
            let picture = from.get(end..)?;
            end += picture.windows(2).position(next).unwrap_or(picture.len());
        }
        let (part, rest) = from.split_at_checked(end)?;
        self.0 = if marker == 0xD9 { &[] } else { rest };
        Some((marker, part))
    }
}

/// The shortest Exif there can be, with nothing but how the picture is turned.
fn only(turn: u8) -> [u8; 26] {
    let mut exif = *b"MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\0\0\0\0\0\0\0";
    exif[19] = turn;
    exif
}

/// How a viewer has to turn the picture, from 2 to 8. Above 4 it lies on its side.
fn turn(exif: &[u8]) -> Option<u8> {
    // Only a JPEG says in front what this is.
    let exif = exif.strip_prefix(b"Exif\0\0").unwrap_or(exif);
    let little = match exif.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let number = |at: usize, len: usize| match little {
        false => number(exif, at, len),
        // The other way round
        true => {
            let digits = exif.get(at..at + len)?.iter().rev();
            Some(digits.fold(0, |n, b| n << 8 | usize::from(*b)))
        }
    };
    let list = number(4, 4)?;
    let mut entries = (0..number(list, 2)?).map(|i| list + 2 + 12 * i);
    let entry = entries.find(|at| number(*at, 2) == Some(0x0112))?;
    let turn = u8::try_from(number(entry + 8, 2)?).ok()?;
    (2..=8).contains(&turn).then_some(turn)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(marker: u8, inside: &[u8]) -> Vec<u8> {
        let len = (inside.len() as u16 + 2).to_be_bytes();
        [&[0xFF, marker], &len[..], inside].concat()
    }

    /// Two entries, the second one with how it's turned, and the place behind them.
    fn exif(little: bool, turn: u16) -> Vec<u8> {
        let two = |n: u16| {
            if little {
                n.to_le_bytes()
            } else {
                n.to_be_bytes()
            }
        };
        let four = |n: u32| {
            if little {
                n.to_le_bytes()
            } else {
                n.to_be_bytes()
            }
        };
        let mut out = b"Exif\0\0".to_vec();
        out.extend(if little { b"II*\0" } else { b"MM\0*" });
        out.extend([four(8).as_slice(), &two(2)].concat());
        for (tag, value) in [(0x010F, 7), (0x0112, turn)] {
            out.extend([&two(tag)[..], &two(3), &four(1), &two(value), &two(0)].concat());
        }
        out.extend([&four(0)[..], b"PLACE 18.52 N"].concat());
        out
    }

    /// A photo of 4000 by 3000 that comes in two passes, with all that can stand around it.
    fn photo(exif: &[u8]) -> Vec<u8> {
        [
            b"\xff\xd8".to_vec(),
            part(0xE0, b"JFIF\0\x01\x01"),
            part(0xE0, b"JFXX\0PLACE"),
            part(0xE1, exif),
            part(0xE1, b"http://ns.adobe.com/xap/1.0/\0PLACE"),
            part(0xE2, b"ICC_PROFILE\0\x01\x01colours"),
            part(0xE2, b"MPF\0PLACE"),
            part(0xED, b"Photoshop 3.0\0PLACE"),
            part(0xEE, b"Adobe\0\x64"),
            part(0xFE, b"PLACE"),
            part(0xDB, b"\0table"),
            b"PLACE\xff\0\xff".to_vec(),
            part(0xC2, b"\x08\x0b\xb8\x0f\xa0\x01\x01\x11\0"),
            part(0xDA, b"\x01\x01\0"),
            b"one\xff\0two\xff\xd0three".to_vec(),
            part(0xC4, b"codes"),
            part(0xDA, b"\x01\x01\0"),
            b"four\xff\0\xff\xd9".to_vec(),
            b"\xff\xd8PLACE in a second picture or a short film\xff\xd9".to_vec(),
        ]
        .concat()
    }

    fn has(bytes: &[u8], what: &[u8]) -> bool {
        bytes.windows(what.len()).any(|w| w == what)
    }

    #[test]
    fn a_photo_goes_out_without_the_place_and_looks_the_same() {
        for (little, turn, want) in [
            (true, 6, (3000, 4000)),
            (false, 8, (3000, 4000)),
            (true, 3, (4000, 3000)),
            (false, 1, (4000, 3000)),
        ] {
            let before = photo(&exif(little, turn));
            let after = alone(&before).unwrap();
            assert!(has(&before, b"PLACE") && !has(&after, b"PLACE"));
            for stays in [
                &b"JFIF"[..],
                b"colours",
                b"Adobe",
                b"\0table",
                b"one\xff\0two\xff\xd0three\xff\xc4",
                b"codes",
            ] {
                assert!(has(&after, stays), "{}", stays.escape_ascii());
            }
            assert!(after.ends_with(b"four\xff\0\xff\xd9"));
            assert_eq!((size(&before), size(&after)), (Some(want), Some(want)));
            assert_eq!(has(&after, b"Exif"), turn != 1);
            assert_eq!(alone(&after).as_ref(), Some(&after), "a second time");
        }
    }

    #[test]
    fn a_png_goes_out_without_its_remarks() {
        let chunk = |kind: &[u8], inside: &[u8]| {
            let len = (inside.len() as u32).to_be_bytes();
            [&len, kind, inside, b"sums"].concat()
        };
        let head = chunk(b"IHDR", b"\0\0\x04\xb0\0\0\x02\x76\x08\x06\0\0\0");
        let (picture, end) = (chunk(b"IDAT", b"what is seen"), chunk(b"IEND", b""));
        let clean = [PNG, &head, &chunk(b"iCCP", b"colours"), &picture, &end].concat();
        let mut full = [PNG, &head, &chunk(b"iCCP", b"colours")].concat();
        for kind in [b"eXIf", b"tEXt", b"zTXt", b"iTXt", b"tIME", b"caBX"] {
            full.extend(chunk(kind, b"PLACE"));
        }
        full.extend([&picture[..], &end, b"PLACE"].concat());
        assert_eq!(alone(&full), Some(clean.clone()));
        assert_eq!(size(&full), Some((1200, 630)));

        // How it's turned stays, and nothing else of what stands there with it.
        assert_eq!(sum(b"IEND"), 0xAE42_6082);
        for (little, turn, want) in [
            (true, 6, (630, 1200)),
            (false, 8, (630, 1200)),
            (true, 3, (1200, 630)),
        ] {
            let turned = [
                &clean[..33],
                &chunk(b"eXIf", &exif(little, turn)[6..]),
                &clean[33..],
            ];
            let before = turned.concat();
            let after = alone(&before).unwrap();
            assert!(has(&before, b"PLACE") && !has(&after, b"PLACE"));
            assert_eq!(after.len(), clean.len() + 38);
            assert_eq!((size(&before), size(&after)), (Some(want), Some(want)));
            assert_eq!(alone(&after).as_ref(), Some(&after), "a second time");
        }
    }

    #[test]
    fn a_broken_file_is_no_picture_and_breaks_nothing() {
        let whole = photo(&exif(true, 6));
        let png = [PNG, b"\0\0\0\x0dIHDR\0\0\x04\xb0\0\0\x02\x76"].concat();
        for bad in [
            &b""[..],
            b"\xff",
            b"\xff\xd8",
            b"GIF89a",
            &png,
            &whole[..150],
        ] {
            assert_eq!(alone(bad), None);
        }
        assert_eq!(size(b"\xff\xd8\xff\xc0\0\x02"), None);
        assert_eq!(size(&png[..20]), None);
        // Wherever it breaks off or a byte is wrong, there's an answer.
        for i in 0..whole.len() {
            let mut wrong = whole.clone();
            wrong[i] = !wrong[i];
            for bytes in [&whole[..i], &wrong] {
                let _ = (alone(bytes), size(bytes));
            }
        }
    }
}
