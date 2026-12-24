//! Finds out which mods are inside another one. Makers can say that on Modrinth, but
//! hardly anyone does, so this looks in the file. It only downloads the parts it needs.

use std::{
    collections::HashMap,
    io::{self, Read, Seek, SeekFrom},
};

use reqwest::{StatusCode, header};
use tokio::runtime::Handle;
use zip::ZipArchive;

use crate::{
    Api, Loader,
    jar::{self, Inside},
};

const BLOCK: u64 = 512 * 1024;
/// Some carry whole programming languages. This keeps those from taking long.
const MAX_BLOCKS: usize = 32;

/// By the SHA-512 of the file, for the loader it was read for.
pub(crate) type Insides = HashMap<(String, Loader), Vec<Inside>>;

/// A file that can be downloaded.
#[derive(Debug, Clone)]
pub(crate) struct FileAt {
    pub url: String,
    pub sha512: String,
    pub size: u64,
}

impl Api {
    /// Empty when the file can't be read, as the rest of the map is still worth
    /// showing then.
    pub(crate) async fn inside(&self, file: FileAt, loader: Loader) -> Vec<Inside> {
        if !self.may_download(&file.url) {
            return Vec::new();
        }
        let key = (file.sha512.clone(), loader);
        if let Some(known) = self.insides.lock().unwrap().get(&key) {
            return known.clone();
        }
        let remote = Remote {
            api: self.clone(),
            runtime: Handle::current(),
            url: file.url,
            size: file.size,
            at: 0,
            blocks: Vec::new(),
            failed: false,
        };
        let read = move || {
            let mut zip = ZipArchive::new(remote).ok()?;
            let found = jar::inside(&mut zip, loader);
            Some((found, zip.into_inner().failed))
        };
        let Ok(Some((found, failed))) = tokio::task::spawn_blocking(read).await else {
            return Vec::new();
        };
        if !failed {
            self.insides.lock().unwrap().insert(key, found.clone());
        }
        found
    }
}

/// Reads a file on the internet as if it was on this PC.
struct Remote {
    api: Api,
    runtime: Handle,
    url: String,
    size: u64,
    at: u64,
    /// What was downloaded, with its place in the file divided by [`BLOCK`].
    blocks: Vec<(u64, Vec<u8>)>,
    /// Whether a download went wrong, so that another try can give more.
    failed: bool,
}

impl Remote {
    fn block(&mut self, number: u64) -> io::Result<&[u8]> {
        let known = self.blocks.iter().position(|(n, _)| *n == number);
        let index = match known {
            Some(index) => index,
            None if self.blocks.len() == MAX_BLOCKS => {
                return Err(io::Error::other("too much to read"));
            }
            None => {
                let data = self.fetch(number).inspect_err(|_| self.failed = true)?;
                self.blocks.push((number, data));
                self.blocks.len() - 1
            }
        };
        Ok(&self.blocks[index].1)
    }

    fn fetch(&self, number: u64) -> io::Result<Vec<u8>> {
        let start = number * BLOCK;
        let end = (start + BLOCK).min(self.size);
        let request = self.api.http.get(&self.url);
        let request = request.header(header::RANGE, format!("bytes={start}-{}", end - 1));
        let data = self.runtime.block_on(async {
            let response = self.api.send(request).await.map_err(io::Error::other)?;
            // Anything else would be the whole file, which can be large.
            if response.status() != StatusCode::PARTIAL_CONTENT {
                return Err(io::Error::other("the server only sends whole files"));
            }
            response.bytes().await.map_err(io::Error::other)
        })?;
        if data.len() as u64 != end - start {
            return Err(io::Error::other("the server sent another part"));
        }
        Ok(data.to_vec())
    }
}

impl Read for Remote {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        if self.at >= self.size || to.is_empty() {
            return Ok(0);
        }
        let from = (self.at % BLOCK) as usize;
        let part = &self.block(self.at / BLOCK)?[from..];
        let count = part.len().min(to.len());
        to[..count].copy_from_slice(&part[..count]);
        self.at += count as u64;
        Ok(count)
    }
}

impl Seek for Remote {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let at = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::End(by) => self.size.checked_add_signed(by),
            SeekFrom::Current(by) => self.at.checked_add_signed(by),
        };
        self.at = at.ok_or_else(|| io::Error::other("before the start of the file"))?;
        Ok(self.at)
    }
}
