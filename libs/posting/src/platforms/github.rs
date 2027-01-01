//! Releases on GitHub. Davandi's GitHub key only reads, so it can't publish one yet.

use super::Platform;
use crate::formats::{Format, POST};

pub const PLATFORM: Platform = Platform {
    id: "github",
    name: "GitHub",
    formats: &[Format {
        platform: "github",
        platform_name: "GitHub",
        format: "release",
        name: "Release",
        title: Some(200),
        text: 125_000,
        repo: true,
        ..POST
    }],
    hosts: &[],
    publisher: None,
};
