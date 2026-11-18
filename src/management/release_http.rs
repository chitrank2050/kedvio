//! Bounded official-release transport; fixture origins exist only in unit tests.

use super::error::Error;
use reqwest::{Client, Url, redirect::Policy};
use std::{io::Write, time::Duration};

pub(super) const ARCHIVE_LIMIT: u64 = 100 * 1024 * 1024;
pub(super) const EXECUTABLE_LIMIT: u64 = 256 * 1024 * 1024;

pub(super) struct Source {
    pub metadata: String,
    pub downloads: String,
    client: Client,
    fixture: Option<Url>,
}

#[cfg(test)]
pub(super) struct FixtureServer {
    pub base: String,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    worker: Option<std::thread::JoinHandle<()>>,
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
impl FixtureServer {
    pub fn new(payloads: Vec<Vec<u8>>) -> Self {
        Self::raw(
            payloads
                .into_iter()
                .map(|payload| {
                    let mut response = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        payload.len()
                    )
                    .into_bytes();
                    response.extend_from_slice(&payload);
                    (Duration::ZERO, response)
                })
                .collect(),
        )
    }

    fn raw(payloads: Vec<(Duration, Vec<u8>)>) -> Self {
        use std::io::Read;
        use std::sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        };
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let worker = std::thread::spawn(move || {
            let mut payloads = payloads.into_iter();
            while !stopped.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
                        let _ = stream.set_write_timeout(Some(Duration::from_secs(1)));
                        let mut request = [0; 8192];
                        if stream.read(&mut request).is_err() {
                            break;
                        }
                        let Some((delay, payload)) = payloads.next() else {
                            break;
                        };
                        std::thread::sleep(delay);
                        if stream.write_all(&payload).is_err() {
                            break;
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(2))
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            base,
            stop,
            worker: Some(worker),
        }
    }
}

#[cfg(test)]
impl Drop for FixtureServer {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn official_url(url: &Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port_or_known_default() == Some(443)
        && matches!(
            url.host_str(),
            Some(
                "api.github.com"
                    | "github.com"
                    | "release-assets.githubusercontent.com"
                    | "objects.githubusercontent.com"
            )
        )
}

impl Source {
    pub fn official() -> Result<Self, Error> {
        Self::new(
            "https://api.github.com/repos/chitrank2050/kedvio/releases/latest".into(),
            "https://github.com/chitrank2050/kedvio/releases/download".into(),
            None,
        )
    }

    fn new(metadata: String, downloads: String, fixture: Option<Url>) -> Result<Self, Error> {
        let allowed_fixture = fixture.clone();
        let client = Client::builder()
            .user_agent(concat!("kedvio/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(15))
            .redirect(Policy::custom(move |attempt| {
                if attempt.previous().len() > 5 || !allowed(attempt.url(), allowed_fixture.as_ref())
                {
                    attempt.error("release redirect refused")
                } else {
                    attempt.follow()
                }
            }))
            .build()
            .map_err(|_| Error::ReleaseUnavailable)?;
        Ok(Self {
            metadata,
            downloads,
            client,
            fixture,
        })
    }

    #[cfg(test)]
    pub fn fixture(base: &str) -> Result<Self, Error> {
        let url = Url::parse(base).map_err(|_| Error::InvalidRelease)?;
        if url.scheme() != "http" || url.host_str() != Some("127.0.0.1") {
            return Err(Error::InvalidRelease);
        }
        Self::new(
            format!("{base}/latest"),
            format!("{base}/download"),
            Some(url),
        )
    }

    pub async fn bytes(&self, url: &str, limit: u64) -> Result<Vec<u8>, Error> {
        let mut output = Vec::new();
        self.fetch(url, limit, Duration::from_secs(15), &mut output, || {
            Ok(false)
        })
        .await?;
        Ok(output)
    }

    pub async fn fetch(
        &self,
        url: &str,
        limit: u64,
        timeout: Duration,
        output: &mut impl Write,
        cancelled: impl Fn() -> Result<bool, Error>,
    ) -> Result<(), Error> {
        let url = Url::parse(url).map_err(|_| Error::InvalidRelease)?;
        if !allowed(&url, self.fixture.as_ref()) {
            return Err(Error::InvalidRelease);
        }
        if cancelled()? {
            return Err(Error::Cancelled);
        }
        let mut response = self
            .client
            .get(url)
            .timeout(timeout)
            .send()
            .await
            .map_err(|_| Error::ReleaseUnavailable)?;
        if !response.status().is_success() {
            return Err(Error::ReleaseUnavailable);
        }
        if response.content_length().is_some_and(|bytes| bytes > limit) {
            return Err(Error::InvalidRelease);
        }
        let mut total = 0u64;
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| Error::ReleaseUnavailable)?
        {
            if cancelled()? {
                return Err(Error::Cancelled);
            }
            total = total
                .checked_add(chunk.len() as u64)
                .ok_or(Error::InvalidRelease)?;
            if total > limit {
                return Err(Error::InvalidRelease);
            }
            output.write_all(&chunk).map_err(|_| Error::Storage)?;
        }
        if cancelled()? {
            return Err(Error::Cancelled);
        }
        Ok(())
    }
}

fn allowed(url: &Url, fixture: Option<&Url>) -> bool {
    if let Some(origin) = fixture {
        url.origin() == origin.origin() && url.username().is_empty() && url.password().is_none()
    } else {
        official_url(url)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;

    #[test]
    fn release_transport_rejects_unapproved_origins() {
        for address in [
            "http://github.com/a",
            "https://github.com.evil.invalid/a",
            "https://user@github.com/a",
            "https://github.com:8443/a",
            "file:///tmp/archive",
        ] {
            assert!(!official_url(&Url::parse(address).unwrap()));
        }
        assert!(official_url(
            &Url::parse("https://release-assets.githubusercontent.com/a").unwrap()
        ));
        let origin = Url::parse("http://127.0.0.1:4312").unwrap();
        assert!(!allowed(
            &Url::parse("http://127.0.0.1:4313/a").unwrap(),
            Some(&origin)
        ));
    }

    #[test]
    fn release_transport_enforces_size_and_redirect_boundaries() {
        for response in [
            "HTTP/1.1 200 OK\r\nContent-Length: 9000\r\nConnection: close\r\n\r\n",
            "HTTP/1.1 302 Found\r\nLocation: https://api.github.com/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n50\r\naaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\r\n0\r\n\r\n",
        ] {
            let server = FixtureServer::raw(vec![(Duration::ZERO, response.as_bytes().to_vec())]);
            let source = Source::fixture(&server.base).unwrap();
            let result = super::super::releases::runtime()
                .unwrap()
                .block_on(source.bytes(&source.metadata, 64));
            assert!(result.is_err());
        }
    }

    #[test]
    fn release_transport_observes_cancellation_and_stalled_response_deadlines() {
        for cancel in [true, false] {
            let delay = if cancel {
                Duration::ZERO
            } else {
                Duration::from_millis(300)
            };
            let server = FixtureServer::raw(vec![(
                delay,
                b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\nConnection: close\r\n\r\nx".to_vec(),
            )]);
            let source = Source::fixture(&server.base).unwrap();
            let calls = std::cell::Cell::new(0);
            let mut output = Vec::new();
            let result = super::super::releases::runtime()
                .unwrap()
                .block_on(source.fetch(
                    &source.metadata,
                    64,
                    if cancel {
                        Duration::from_secs(15)
                    } else {
                        Duration::from_millis(40)
                    },
                    &mut output,
                    || {
                        let count = calls.get();
                        calls.set(count + 1);
                        Ok(cancel && count > 0)
                    },
                ));
            if cancel {
                assert!(matches!(result, Err(Error::Cancelled)));
            } else {
                assert!(matches!(result, Err(Error::ReleaseUnavailable)));
            }
        }
    }
}
