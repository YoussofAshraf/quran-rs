//! The only code that talks to the network. Three fixed HTTPS hosts, URLs
//! built by [`crate::model`] and [`crate::tafsir`] from numbers and listed
//! reciter ids, 25-second timeouts, no redirects, and size-capped bodies.

use std::sync::LazyLock;
use std::time::Duration;

use crate::model::{self, SurahError, SurahText};
use crate::tafsir::{self, Part, Tafsir, TafsirError};

/// JSON answers: a surah or a tafseer is well under this.
pub const MAX_JSON: usize = 4_000_000;
/// One ayah's MP3. The longest (2:282 at 128 kbit/s, slow mujawwad) is ~6 MB.
pub const MAX_AUDIO: usize = 16_000_000;
pub const TIMEOUT: Duration = Duration::from_secs(25);

const HOSTS: [&str; 3] = [
    "https://api.alquran.cloud/",
    "https://cdn.islamic.network/",
    "https://api.quran.com/",
];

static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(TIMEOUT)
        .connect_timeout(Duration::from_secs(10))
        .user_agent(concat!("quran-desktop/", env!("CARGO_PKG_VERSION")))
        .build()
        .expect("TLS backend available")
});

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchError {
    /// No answer: offline, timeout, DNS, TLS.
    Network,
    /// An answer, but not 200.
    Status(u16),
    /// Bigger than allowed.
    TooLarge,
    /// A URL outside the three hosts. Never happens with URLs from the model.
    Refused,
}

/// GETs `url`, reading at most `max` bytes.
pub async fn get(url: &str, max: usize) -> Result<Vec<u8>, FetchError> {
    if !HOSTS.iter().any(|h| url.starts_with(h)) {
        return Err(FetchError::Refused);
    }
    let resp = CLIENT
        .get(url)
        .send()
        .await
        .map_err(|_| FetchError::Network)?;
    let code = resp.status().as_u16();
    if code != 200 {
        return Err(FetchError::Status(code));
    }
    if resp.content_length().is_some_and(|n| n > max as u64) {
        return Err(FetchError::TooLarge);
    }
    let mut body = Vec::new();
    let mut resp = resp;
    while let Some(chunk) = resp.chunk().await.map_err(|_| FetchError::Network)? {
        if body.len() + chunk.len() > max {
            return Err(FetchError::TooLarge);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// Why a surah couldn't be shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadError {
    Network,
    Data,
}

/// A surah's text and audio links for a reciter, checked to be that surah.
pub async fn fetch_surah(surah: u16, reciter: String) -> Result<SurahText, LoadError> {
    let url = model::surah_url(i64::from(surah), &reciter).ok_or(LoadError::Data)?;
    let body = get(&url, MAX_JSON).await.map_err(|e| match e {
        FetchError::Network => LoadError::Network,
        _ => LoadError::Data,
    })?;
    let text = std::str::from_utf8(&body).map_err(|_| LoadError::Data)?;
    model::parse_surah(text, surah, &reciter).map_err(|e| match e {
        SurahError::Parse
        | SurahError::Shape
        | SurahError::Surah
        | SurahError::Count
        | SurahError::Ayah
        | SurahError::Audio => LoadError::Data,
    })
}

/// The four tafseer answers for one ayah, fetched together.
pub async fn fetch_tafsir(surah: u16, ayah: u16) -> Result<Tafsir, TafsirError> {
    let count = crate::data::surah(surah).ayat;
    let urls = tafsir::tafsir_urls(i64::from(surah), i64::from(ayah), i64::from(count));
    if urls.is_empty() {
        return Err(TafsirError::Data);
    }
    let parts = futures::future::join_all(urls.iter().map(|u| async move {
        match get(u, MAX_JSON).await {
            Ok(body) => Part {
                code: 200,
                body: String::from_utf8_lossy(&body).into_owned(),
            },
            Err(FetchError::Status(c)) => Part {
                code: c,
                body: String::new(),
            },
            Err(FetchError::TooLarge | FetchError::Refused) => Part {
                code: 413,
                body: String::new(),
            },
            Err(FetchError::Network) => Part {
                code: 0,
                body: String::new(),
            },
        }
    }))
    .await;
    tafsir::parse_tafsir(&parts, surah, ayah)
}

/// One ayah's recitation, only from a link that passed [`model::is_audio_url`].
pub async fn fetch_audio(url: String) -> Result<Vec<u8>, FetchError> {
    if !model::is_audio_url(&url) {
        return Err(FetchError::Refused);
    }
    get(&url, MAX_AUDIO).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_other_hosts() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        assert_eq!(
            rt.block_on(get("https://example.com/", 10)),
            Err(FetchError::Refused)
        );
        assert_eq!(
            rt.block_on(get("http://api.alquran.cloud/v1/surah/1", 10)),
            Err(FetchError::Refused)
        );
        assert_eq!(
            rt.block_on(fetch_audio("https://evil.example/x.mp3".into())),
            Err(FetchError::Refused)
        );
    }
}
