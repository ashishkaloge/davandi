//! What a format can ask for. Each platform's module lists its own, and the editor, the queue and
//! the agents all read them from there.

use crate::platforms;
use anyhow::{Context, Result, ensure};
use davandi_history::db::Draft;
use serde::Serialize;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Media {
    None,
    /// A picture may come with it.
    Picture,
    /// A picture has to.
    NeedsPicture,
    NeedsVideo,
    NeedsEither,
}

/// What a platform fetches from a public web address. One that fetches its pictures has no use for
/// one on this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Fetches {
    Nothing,
    Pictures,
    /// Pictures, and only JPEG ones
    Jpegs,
}

/// How a platform counts a text against its limit. The dashboard counts the same way, in
/// `count.ts`, and both are held to the same examples.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Count {
    /// The way browsers do (UTF-16), so most emoji count as two.
    Units,
    /// What a reader sees as one character. Bluesky's way.
    Seen,
    /// Threads: an emoji counts as its bytes, and everything else as one.
    EmojiBytes,
    /// X: a link is always 23, and an emoji or a character of a wide script is two.
    Weighted,
    /// YouTube's descriptions, where a letter of the Devanagari script is three.
    Bytes,
}

#[derive(Debug, Serialize)]
pub struct Format {
    pub platform: &'static str,
    pub format: &'static str,
    /// False for one that can't go out from a user's own computer. Drafts in it from an earlier
    /// version still open.
    pub shown: bool,
    /// How the text and the comments are counted. A title is always counted in units.
    pub count: Count,
    pub platform_name: &'static str,
    pub name: &'static str,
    /// The longest title, where there is one. A title is always needed then.
    pub title: Option<usize>,
    /// The longest text. 0 where the platform takes none.
    pub text: usize,
    pub needs_text: bool,
    /// How many comments of your own can follow, and how long each may be.
    pub comments: usize,
    pub comment: usize,
    pub media: Media,
    /// How many pictures can go out together.
    pub pictures: usize,
    /// The largest file in bytes, where that's less than Davandi itself takes.
    pub largest: Option<u64>,
    pub fetches: Fetches,
    /// Takes one subject beside the text.
    pub topic: bool,
    /// Asks who can see it and whether it's made for children.
    pub audience: bool,
    /// Takes a picture to stand for the video.
    pub cover: bool,
    /// Belongs to a repo and a tag.
    pub repo: bool,
    /// What only this platform asks for.
    #[serde(skip)]
    pub check: fn(&Draft) -> Option<&'static str>,
}

/// A plain text post without a picture or comments. Each platform's module says what differs.
pub const POST: Format = Format {
    platform: "",
    platform_name: "",
    format: "post",
    name: "Post",
    shown: true,
    count: Count::Units,
    title: None,
    text: 0,
    needs_text: true,
    comments: 0,
    comment: 0,
    media: Media::None,
    pictures: 1,
    largest: None,
    fetches: Fetches::Nothing,
    topic: false,
    audience: false,
    cover: false,
    repo: false,
    check: |_| None,
};

/// The longest description of a picture. Every platform that takes one has room for this much.
const ALT: usize = 1_000;
/// A cover is a small picture everywhere.
const LARGEST_COVER: u64 = 2_000_000;
pub const VISIBILITIES: [&str; 3] = ["public", "unlisted", "private"];

pub fn all() -> impl Iterator<Item = &'static Format> {
    platforms::ALL.iter().flat_map(|p| p.formats)
}

pub fn find(platform: &str, format: &str) -> Option<&'static Format> {
    all().find(|f| f.platform == platform && f.format == format)
}

const LINK_LENGTH: usize = 23;

fn is_emoji(c: char) -> bool {
    matches!(c as u32, 0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0x2B00..=0x2BFF | 0xFE0F)
}

impl Count {
    pub fn of(self, text: &str) -> usize {
        match self {
            Count::Units => text.encode_utf16().count(),
            Count::Seen => text.graphemes(true).count(),
            Count::EmojiBytes => text
                .graphemes(true)
                .map(|g| {
                    if g.contains(is_emoji) {
                        g.len()
                    } else {
                        g.chars().count()
                    }
                })
                .sum(),
            Count::Weighted => {
                let mut n = 0;
                let mut rest = text;
                while let Some((at, link)) = links(rest).next() {
                    n += weight(&rest[..at]) + LINK_LENGTH;
                    rest = &rest[at + link.len()..];
                }
                n + weight(rest)
            }
            Count::Bytes => text.len(),
        }
    }

    fn over(self, text: &str, max: usize) -> Option<String> {
        let n = self.of(text).checked_sub(max).filter(|n| *n > 0)?;
        Some(format!("{n} character{}", if n == 1 { "" } else { "s" }))
    }
}

fn weight(text: &str) -> usize {
    let one = |c: char| matches!(c as u32, 0..=4351 | 8192..=8205 | 8208..=8223 | 8242..=8247);
    text.graphemes(true)
        .map(|g| match g.contains(is_emoji) {
            true => 2,
            false => g.chars().map(|c| if one(c) { 1 } else { 2 }).sum(),
        })
        .sum()
}

/// The web addresses in a text, each with the byte it starts at. The point or bracket after one
/// belongs to the sentence.
pub fn links(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut from = 0;
    std::iter::from_fn(move || {
        loop {
            let at = from + text[from..].find("http")?;
            let word = text[at..].split(char::is_whitespace).next().unwrap_or("");
            let link = word.trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '"', '\'']);
            from = at + 4;
            let host = link
                .strip_prefix("https://")
                .or_else(|| link.strip_prefix("http://"));
            if host.is_some_and(|h| h.starts_with(|c: char| c.is_alphanumeric())) {
                from = at + link.len();
                return Some((at, link));
            }
        }
    })
}

pub fn is_video(file: &str) -> bool {
    file.ends_with(".mp4") || file.ends_with(".mov")
}

/// Told by the name, because Davandi names each file after what is inside.
pub fn content_type(file: &str) -> &'static str {
    match file.rsplit('.').next() {
        Some("png") => "image/png",
        Some("mp4") => "video/mp4",
        Some("mov") => "video/quicktime",
        _ => "image/jpeg",
    }
}

/// Davandi hands this address to the platform and never opens it itself. An address that carries
/// a login or a signature would make that public, so only a plain one goes into a draft.
pub fn check_address(url: &str) -> Result<()> {
    let invalid = "Use a public HTTPS image address without a login, query or fragment.";
    let uri = url.parse::<ureq::http::Uri>().ok().context(invalid)?;
    let host = uri.host().context(invalid)?;
    let suffix = host
        .rsplit_once('.')
        .map(|(_, t)| t.to_ascii_lowercase())
        .context(invalid)?;
    ensure!(
        url.starts_with("https://")
            && !url.contains(['?', '#', '\\'])
            && uri.authority().is_some_and(|a| a.as_str() == host)
            && host.split('.').all(|label| !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-'))
            && suffix.len() >= 2
            && suffix.bytes().all(|b| b.is_ascii_alphabetic())
            && !matches!(
                suffix.as_str(),
                "localhost" | "local" | "lan" | "internal" | "home" | "arpa" | "onion"
            ),
        invalid
    );
    Ok(())
}

pub fn check_topic(topic: &str) -> Result<()> {
    ensure!(
        topic.trim() == topic
            && topic.chars().count() <= 50
            && !topic.contains(['.', '&'])
            && !topic.contains(char::is_control),
        "Use one topic of up to 50 characters without periods or ampersands."
    );
    Ok(())
}

/// `2 MB` or `2.4 MB`, never rounded down to a size that would have been fine.
fn megabytes(bytes: u64) -> String {
    let tenths = bytes.div_ceil(100_000);
    match tenths % 10 {
        0 => format!("{} MB", tenths / 10),
        n => format!("{}.{n} MB", tenths / 10),
    }
}

const NTH: [&str; 4] = ["first", "second", "third", "fourth"];

impl Format {
    /// What still has to change before this can go out, in words for the user. Empty when ready.
    pub fn problems(&self, d: &Draft) -> Vec<String> {
        let mut out = Vec::new();
        let name = self.platform_name;
        if self.repo && d.repo.trim().is_empty() {
            out.push("Choose the repo.".into());
        }
        if self.repo && d.tag.trim().is_empty() {
            out.push("Add the tag, such as v1.0.".into());
        }
        if let Some(max) = self.title {
            if d.title.trim().is_empty() {
                out.push("Add a title.".into());
            } else if let Some(by) = Count::Units.over(&d.title, max) {
                out.push(format!("The title is {by} too long."));
            }
        }
        let fetched = self.fetches != Fetches::Nothing && !d.image_url.is_empty();
        if self.needs_text && d.text.trim().is_empty() && !fetched {
            out.push("Write something first.".into());
        }
        if let Some(by) = self.count.over(&d.text, self.text)
            && self.text > 0
        {
            out.push(format!("The text is {by} too long."));
        }
        let written = d.comments.iter().rposition(|c| !c.trim().is_empty());
        if written.is_some_and(|last| last >= self.comments) {
            out.push(match self.comments {
                0 => format!("Take the comments away: Davandi can't add any on {name}."),
                n => format!("Keep the first {n} comments. No more can follow a post."),
            });
        }
        for (i, c) in d.comments.iter().take(self.comments).enumerate() {
            if let Some(by) = self.count.over(c, self.comment) {
                out.push(format!("The {} comment is {by} too long.", NTH[i.min(3)]));
            }
        }
        self.media_problems(d, &mut out);
        if !d.topic.is_empty() {
            match self.topic {
                true => out.extend(check_topic(&d.topic).err().map(|e| e.to_string())),
                false => out.push(format!("Take the topic away: {name} has no place for it.")),
            }
        }
        if self.audience {
            if !VISIBILITIES.contains(&&*d.extra.visibility) {
                out.push("Choose who can see the video.".into());
            }
            if d.extra.made_for_kids.is_none() {
                out.push("Say whether the video is made for children.".into());
            }
        // A no is true of every other post too, and an agent may well say it.
        } else if d.extra.made_for_kids == Some(true) || !d.extra.visibility.is_empty() {
            out.push(format!("Take the video settings away: {name} has none."));
        }
        if d.extra.cover.is_some() && !self.cover {
            out.push(format!("Take the thumbnail away: {name} takes none here."));
        }
        out.extend((self.check)(d).map(Into::into));
        out
    }

    fn media_problems(&self, d: &Draft, out: &mut Vec<String>) {
        let name = self.platform_name;
        let fetches = self.fetches != Fetches::Nothing;
        let address = d.image_url.to_ascii_lowercase();
        let video = d.media.as_deref().map(is_video);
        if !address.is_empty() && !fetches {
            out.push(format!(
                "Take the image address away: {name} takes no address here."
            ));
        } else if !address.is_empty() {
            out.extend(check_address(&d.image_url).err().map(|e| e.to_string()));
            if self.fetches == Fetches::Jpegs
                && !address.ends_with(".jpg")
                && !address.ends_with(".jpeg")
            {
                out.push(format!(
                    "{name} takes only JPEG pictures, so the address has to end in .jpg."
                ));
            }
        }
        match (self.media, video) {
            (Media::None | Media::NeedsPicture, Some(false)) if fetches => {
                out.push(format!(
                    "Use a public image address on {name}. It can't take a picture from this computer."
                ));
            }
            (Media::NeedsPicture, None) if fetches && !address.is_empty() => {}
            (Media::NeedsPicture, None | Some(true)) => out.push("Add a picture.".into()),
            (Media::NeedsVideo, None | Some(false)) => out.push("Add a video.".into()),
            (Media::NeedsEither, None) => out.push("Add a picture or a video.".into()),
            (Media::None, Some(video)) => {
                let what = if video { "video" } else { "picture" };
                out.push(format!(
                    "Take the {what} away: {name} takes none from Davandi."
                ));
            }
            (Media::Picture, Some(true)) => {
                out.push("Use a picture here, not a video.".into());
            }
            _ => {}
        }
        let more = &d.extra.more_pictures;
        if !more.is_empty() && (video != Some(false) || more.iter().any(|p| is_video(&p.media))) {
            out.push("Only pictures can go out together.".into());
        } else if more.len() + 1 > self.pictures && video == Some(false) {
            out.push(match self.pictures {
                1 => format!("Keep one picture: {name} takes no more here."),
                n => format!("Keep {n} pictures: {name} takes no more."),
            });
        }
        for (i, (_, alt)) in d.attached().enumerate() {
            if alt.encode_utf16().count() > ALT {
                let nth = NTH[i.min(3)];
                out.push(format!(
                    "Keep the {nth} picture's description under {ALT} characters."
                ));
            }
        }
    }

    /// Whether a file of this size can go out in this format. Said as soon as it's attached, and
    /// not when the post is due.
    pub fn fits(&self, d: &Draft, file: &str, size: u64) -> Result<()> {
        let cover = d.extra.cover.as_deref() == Some(file);
        let most = if cover {
            LARGEST_COVER
        } else {
            self.largest.unwrap_or(u64::MAX)
        };
        let what = match (cover, is_video(file)) {
            (true, _) => "thumbnail",
            (_, true) => "video",
            _ => "picture",
        };
        ensure!(
            size <= most,
            "This {what} is {} and {} takes {}.",
            megabytes(size),
            self.platform_name,
            megabytes(most)
        );
        Ok(())
    }

    /// The comments that really go out, in order.
    pub fn comments_of<'a>(&self, d: &'a Draft) -> impl Iterator<Item = &'a str> {
        d.comments
            .iter()
            .take(self.comments)
            .map(|c| c.trim())
            .filter(|c| !c.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use davandi_history::db::Picture;

    /// `apps/ui/src/lib/count.ts` is held to the same file.
    #[test]
    fn counts_like_the_dashboard_and_the_platforms() {
        let examples: Vec<(String, [usize; 5])> =
            serde_json::from_str(include_str!("../lengths.json")).unwrap();
        for (text, want) in examples {
            let got = [
                Count::Units,
                Count::Seen,
                Count::EmojiBytes,
                Count::Weighted,
                Count::Bytes,
            ]
            .map(|c| c.of(&text));
            assert_eq!(got, want, "{text}");
        }
    }

    #[test]
    fn a_picture_that_is_too_big_is_never_called_as_big_as_allowed() {
        let sizes = [2_000_000, 2_000_001, 2_449_999, 300_000_000].map(megabytes);
        assert_eq!(sizes, ["2 MB", "2.1 MB", "2.5 MB", "300 MB"]);
    }

    #[test]
    fn says_which_pictures_a_platform_does_not_take() {
        let picture = |n: usize| Picture {
            media: format!("{n}.png"),
            alt: String::new(),
        };
        let says = |platform: &str, change: &dyn Fn(&mut Draft)| {
            let format = find(platform, "post").unwrap();
            let mut d = Draft {
                text: "Hello".into(),
                media: Some("0.png".into()),
                ..Default::default()
            };
            change(&mut d);
            format.problems(&d).join(" ")
        };
        assert_eq!(says("bluesky", &|_| {}), "");
        let four = |d: &mut Draft| d.extra.more_pictures = (1..4).map(picture).collect();
        assert_eq!(says("bluesky", &four), "");
        let five = |d: &mut Draft| d.extra.more_pictures = (1..5).map(picture).collect();
        assert_eq!(
            says("bluesky", &five),
            "Keep 4 pictures: Bluesky takes no more."
        );
        let video = |d: &mut Draft| {
            d.extra.more_pictures = vec![picture(1)];
            d.extra.more_pictures[0].media = "clip.mp4".into();
        };
        assert_eq!(
            says("linkedin", &video),
            "Only pictures can go out together."
        );
        let long = |d: &mut Draft| d.extra.alt = "x".repeat(1_001);
        let want = "Keep the first picture's description under 1000 characters.";
        assert_eq!(says("linkedin", &long), want);
        assert!(says("threads", &|_| {}).contains("public image address"));
        assert!(says("x", &|_| {}).contains("takes none from Davandi"));
        let address = |d: &mut Draft| {
            d.media = None;
            d.image_url = "https://example.org/a.jpg".into();
        };
        assert_eq!(says("threads", &address), "");
        assert!(says("bluesky", &address).contains("takes no address here"));
        let hidden = |d: &mut Draft| d.extra.visibility = "private".into();
        assert!(says("bluesky", &hidden).contains("video settings"));
        let children = |yes| move |d: &mut Draft| d.extra.made_for_kids = Some(yes);
        assert!(says("bluesky", &children(true)).contains("video settings"));
        assert_eq!(says("bluesky", &children(false)), "");
    }

    #[test]
    fn finds_links_without_what_follows_them() {
        let text = "See https://a.dev/x?y=1, (http://b.io) http:// and httpx.";
        let found: Vec<_> = links(text).map(|(_, l)| l).collect();
        assert_eq!(found, ["https://a.dev/x?y=1", "http://b.io"]);
    }
}
