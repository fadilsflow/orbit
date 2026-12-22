use std::{process::Command, time::Duration};

use anyhow::{Context, Result, ensure};
use rune::{Image, ImageCache, ImageLimits};

use super::{AppHandle, State};
use crate::process::bounded;

pub(super) enum Avatar {
    Loading,
    Ready(Image),
    Unavailable(String),
}

pub(super) fn valid_login(login: &str) -> bool {
    let bytes = login.as_bytes();
    (1..=39).contains(&bytes.len())
        && bytes[0].is_ascii_alphanumeric()
        && bytes[bytes.len() - 1].is_ascii_alphanumeric()
        && bytes
            .iter()
            .all(|ch| ch.is_ascii_alphanumeric() || *ch == b'-')
}

pub(super) fn refresh(state: &mut State) {
    let Some(handle) = state.handle.clone() else {
        return;
    };
    let mut pending = Vec::new();
    for login in state
        .data
        .projects
        .iter()
        .filter_map(|project| {
            let value = project.appearance.as_ref()?;
            (value["kind"] == "github")
                .then(|| value["value"].as_str())
                .flatten()
        })
        .filter(|login| valid_login(login))
    {
        if !state.avatars.contains_key(login) {
            state.avatars.insert(login.into(), Avatar::Loading);
            pending.push(login.to_owned());
        }
    }
    if pending.is_empty() {
        return;
    }
    if let Err(error) = rune::task::spawn("GitHub project avatars", move || {
        for login in pending {
            let bytes = download(&login);
            handle.update(move |state, _| store(state, login, bytes));
        }
    }) {
        for avatar in state
            .avatars
            .values_mut()
            .filter(|value| matches!(value, Avatar::Loading))
        {
            *avatar = Avatar::Unavailable(error.to_string());
        }
    }
}

fn store(state: &mut State, login: String, bytes: Result<Vec<u8>>) {
    let entry = match bytes {
        Ok(bytes) => {
            let cache = state.avatar_cache.get_or_insert_with(|| {
                let handle: Option<AppHandle<State>> = state.handle.clone();
                ImageCache::new(std::sync::Arc::new(move || {
                    if let Some(handle) = &handle {
                        handle.wake();
                    }
                }))
            });
            Avatar::Ready(
                cache.load_with_limits(
                    bytes,
                    ImageLimits::new()
                        .with_max_side(256)
                        .with_max_pixels(65_536),
                ),
            )
        }
        Err(error) => Avatar::Unavailable(error.to_string()),
    };
    state.avatars.insert(login, entry);
}

fn download(login: &str) -> Result<Vec<u8>> {
    ensure!(valid_login(login), "Invalid GitHub username");
    let url = format!("https://github.com/{login}.png?size=64");
    let request = |url: &str, header: bool| -> Result<_> {
        let mut curl = Command::new("/usr/bin/curl");
        curl.args([
            "-q",
            "--silent",
            "--show-error",
            "--fail",
            "--proto",
            "=https",
            "--max-time",
            "5",
        ]);
        if header {
            curl.arg("--head");
        }
        curl.arg("--").arg(url);
        let output = bounded(&mut curl, Duration::from_secs(6), 256 * 1024)?;
        ensure!(output.status.success(), "GitHub avatar is unavailable");
        Ok(output.stdout)
    };
    let headers = String::from_utf8(request(&url, true)?)?;
    let redirect = headers
        .lines()
        .filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("location")
                .then_some(value.trim())
        })
        .next_back()
        .context("GitHub did not return an avatar URL")?;
    let path = redirect
        .strip_prefix("https://avatars.githubusercontent.com/")
        .context("Unexpected GitHub avatar host")?;
    ensure!(
        !path.is_empty() && !path.contains(['\r', '\n', '\\', ' ']),
        "Invalid GitHub avatar URL"
    );
    let bytes = request(redirect, false)?;
    ensure!(
        bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.starts_with(&[0xff, 0xd8, 0xff]),
        "Unsupported avatar image format"
    );
    Ok(bytes)
}
