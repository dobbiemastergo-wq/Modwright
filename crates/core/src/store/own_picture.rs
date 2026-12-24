//! The picture that a modpack has on Modrinth, for packs that were made from one.

use std::fs;

use base64::{Engine, prelude::BASE64_STANDARD};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};

use super::{
    Store, read_pack,
    settings::{COVER, MAX_PICTURE_BYTES, PICTURE},
    whole::on_modrinth,
};
use crate::{Api, Result};

/// Is in a pack's folder once this was looked up. After that the player decides,
/// so a picture that they remove stays away.
pub(super) const LOOKED: &str = "own-picture";

/// Both are image files as base64. The interface makes the pack's picture of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OwnPicture {
    pub icon: String,
    /// The author's favourite from the gallery.
    pub behind: Option<String>,
}

#[derive(Deserialize)]
struct Pictures {
    icon_url: Option<String>,
    /// As large as the author made it.
    #[serde(default)]
    raw_icon_url: Option<String>,
    #[serde(default)]
    gallery: Vec<InGallery>,
}

#[derive(Deserialize)]
struct InGallery {
    url: String,
    #[serde(default)]
    raw_url: Option<String>,
    #[serde(default)]
    featured: bool,
}

impl Store {
    /// Nothing if the pack isn't from Modrinth, if it already has a picture or a
    /// chosen landscape, or if this was asked before.
    pub async fn own_picture(&self, api: &Api, id: &str) -> Result<Option<OwnPicture>> {
        let folder = self.folder(id)?;
        if [LOOKED, PICTURE, COVER]
            .iter()
            .any(|name| folder.join(name).exists())
        {
            return Ok(None);
        }
        let found = match on_modrinth(api, &read_pack(&folder)?).await? {
            Some((project, _)) => pictures_of(api, &project).await?,
            None => None,
        };
        fs::write(folder.join(LOOKED), b"")?;
        Ok(found)
    }
}

async fn pictures_of(api: &Api, project: &str) -> Result<Option<OwnPicture>> {
    let url = api.modrinth(&format!("/project/{project}"));
    let found: Pictures = match api.get(url, &[]).await {
        // The modpack was taken down.
        Err(error) if error.is_not_found() => return Ok(None),
        found => found?,
    };
    let Some(icon) = first_of(api, [found.raw_icon_url, found.icon_url]).await? else {
        return Ok(None);
    };
    let behind = match found.gallery.into_iter().find(|p| p.featured) {
        Some(picture) => first_of(api, [picture.raw_url, Some(picture.url)]).await?,
        None => None,
    };
    Ok(Some(OwnPicture { icon, behind }))
}

/// The first of these that can be used. Only fails when there is no connection, so
/// that it is tried again another time.
async fn first_of(api: &Api, urls: [Option<String>; 2]) -> Result<Option<String>> {
    for url in urls.into_iter().flatten() {
        if let Some(bytes) = fetch(api, &url).await? {
            return Ok(Some(BASE64_STANDARD.encode(bytes)));
        }
    }
    Ok(None)
}

async fn fetch(api: &Api, url: &str) -> Result<Option<Vec<u8>>> {
    if !api.may_download(url) {
        return Ok(None);
    }
    let response = match api.send(api.http.get(url)).await {
        Err(error) if error.is_not_found() => return Ok(None),
        response => response?,
    };
    let mut stream = response.bytes_stream();
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        bytes.extend_from_slice(&chunk?);
        if bytes.len() > MAX_PICTURE_BYTES {
            return Ok(None);
        }
    }
    Ok(Some(bytes))
}
