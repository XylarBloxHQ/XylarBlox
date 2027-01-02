use super::request::test_server;
use anyhow::{Context, ensure};
use gtk::gdk::prelude::TextureExt;
use gtk::{gdk, glib};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::sync::LazyLock;
use std::thread;
use std::time::Duration;

const DOWNLOADS_AT_ONCE: usize = 6;
const LARGEST_IMAGE: u64 = 8 * 1024 * 1024;
const MOST_REMEMBERED_IMAGES: usize = 400;
const MOST_REMEMBERED_PIXELS: u64 = 8 * 1024 * 1024;
const PAUSE_BEFORE_ASKING_AGAIN: Duration = Duration::from_millis(700);
const IMAGE_HOST: &str = ".rbxcdn.com";

type Waiting = Box<dyn FnOnce(&gdk::Texture)>;

#[derive(Default)]
struct ImageCache {
    recent: VecDeque<(String, gdk::Texture)>,
    pixels: u64,
}

fn pixels(texture: &gdk::Texture) -> u64 {
    texture.width() as u64 * texture.height() as u64
}

impl ImageCache {
    fn get(&mut self, url: &str) -> Option<gdk::Texture> {
        let index = self.recent.iter().position(|(key, _)| key == url)?;
        let entry = self.recent.remove(index)?;
        let texture = entry.1.clone();
        self.recent.push_front(entry);
        Some(texture)
    }

    fn remember(&mut self, url: String, texture: &gdk::Texture) {
        let size = pixels(texture);
        if size > MOST_REMEMBERED_PIXELS {
            return;
        }
        while self.pixels + size > MOST_REMEMBERED_PIXELS
            || self.recent.len() >= MOST_REMEMBERED_IMAGES
        {
            let (_, oldest) = self.recent.pop_back().unwrap();
            self.pixels -= pixels(&oldest);
        }
        self.pixels += size;
        self.recent.push_front((url, texture.clone()));
    }
}

struct Download {
    url: String,
    answer: async_channel::Sender<anyhow::Result<gdk::Texture>>,
}

static DOWNLOADS: LazyLock<async_channel::Sender<Download>> = LazyLock::new(|| {
    let (sender, receiver) = async_channel::unbounded::<Download>();
    for _ in 0..DOWNLOADS_AT_ONCE {
        let receiver = receiver.clone();
        thread::spawn(move || {
            while let Ok(download) = receiver.recv_blocking() {
                let _ = download
                    .answer
                    .send_blocking(fetch_patiently(&download.url));
            }
        });
    }
    sender
});

thread_local! {
    static REMEMBERED: RefCell<Option<ImageCache>> = RefCell::new(Some(ImageCache::default()));
    static WAITING: RefCell<HashMap<String, Vec<Waiting>>> = RefCell::default();
}

pub fn follow_game(state: &crate::state::AppState) {
    state.follow_properties(&["running"], |state| {
        REMEMBERED.replace((!state.running()).then(ImageCache::default));
    });
}

fn deliver(url: String, texture: &gdk::Texture, waiting: Vec<Waiting>) {
    REMEMBERED.with_borrow_mut(|cache| {
        if let Some(cache) = cache {
            cache.remember(url, texture);
        }
    });
    for show in waiting {
        show(texture);
    }
}

pub fn show(url: &str, when_ready: impl FnOnce(&gdk::Texture) + 'static) {
    if url.is_empty() {
        return;
    }
    if let Some(texture) = REMEMBERED.with_borrow_mut(|cache| cache.as_mut()?.get(url)) {
        when_ready(&texture);
        return;
    }
    let is_first = WAITING.with_borrow_mut(|waiting| {
        let waiting = waiting.entry(url.to_owned()).or_default();
        waiting.push(Box::new(when_ready));
        waiting.len() == 1
    });
    if !is_first {
        return;
    }

    let (sender, receiver) = async_channel::bounded(1);
    let url = url.to_owned();
    let _ = DOWNLOADS.send_blocking(Download {
        url: url.clone(),
        answer: sender,
    });
    glib::spawn_future_local(async move {
        let image = receiver.recv().await;
        let waiting = WAITING
            .with_borrow_mut(|waiting| waiting.remove(&url))
            .unwrap_or_default();
        match image {
            Ok(Ok(texture)) => deliver(url, &texture, waiting),
            Ok(Err(error)) => eprintln!("Couldn't show a Roblox picture: {error:#}"),
            Err(_) => {}
        }
    });
}

fn fetch_patiently(url: &str) -> anyhow::Result<gdk::Texture> {
    fetch(url).or_else(|_| {
        thread::sleep(PAUSE_BEFORE_ASKING_AGAIN);
        fetch(url)
    })
}

fn fetch(url: &str) -> anyhow::Result<gdk::Texture> {
    ensure!(
        is_from_roblox(url) || test_server().is_some_and(|server| url.starts_with(&server)),
        "it isn't on Roblox's image servers"
    );
    let bytes = super::super::req_agent::api_agent()
        .get(url)
        .call()?
        .body_mut()
        .with_config()
        .limit(LARGEST_IMAGE)
        .read_to_vec()?;
    gdk::Texture::from_bytes(&glib::Bytes::from_owned(bytes)).context("it isn't a picture")
}

fn is_from_roblox(url: &str) -> bool {
    glib::Uri::parse(url, glib::UriFlags::NONE).is_ok_and(|url| {
        url.scheme() == "https" && url.host().is_some_and(|host| host.ends_with(IMAGE_HOST))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gtk::prelude::*;

    fn picture(side: usize) -> gdk::Texture {
        gdk::MemoryTexture::new(
            side as i32,
            side as i32,
            gdk::MemoryFormat::G8,
            &glib::Bytes::from_owned(vec![0u8; side * side]),
            side,
        )
        .upcast()
    }

    #[test]
    fn large_thumbnails_evict_the_least_recently_used_pictures() {
        let mut cache = ImageCache::default();
        let texture = picture(1024);
        for id in 0..8 {
            cache.remember(id.to_string(), &texture);
        }
        assert!(cache.get("0").is_some());
        cache.remember("8".into(), &texture);
        assert!(cache.get("1").is_none());
        assert!(cache.get("0").is_some());
        assert!(cache.get("8").is_some());
        assert_eq!(cache.pixels, MOST_REMEMBERED_PIXELS);
    }

    #[test]
    fn starting_roblox_releases_images_even_if_more_arrive_during_play() {
        let state: crate::state::AppState = glib::Object::new();
        follow_game(&state);
        let first = picture(2);
        let reference = first.downgrade();
        deliver("first".into(), &first, vec![]);
        drop(first);
        assert!(reference.upgrade().is_some());
        state.set_client_running(crate::state::Client::Player, true);
        assert!(reference.upgrade().is_none());

        let late = picture(3);
        let reference = late.downgrade();
        let seen = std::rc::Rc::new(std::cell::Cell::new(0));
        let width = seen.clone();
        deliver(
            "late".into(),
            &late,
            vec![Box::new(move |t| width.set(t.width()))],
        );
        assert_eq!(seen.get(), 3);
        drop(late);
        assert!(reference.upgrade().is_none());
        state.set_client_running(crate::state::Client::Player, false);
        deliver("next".into(), &picture(4), vec![]);
        show("next", |texture| assert_eq!(texture.width(), 4));
        state.set_client_running(crate::state::Client::Player, true);
    }

    #[test]
    fn only_loads_pictures_from_robloxs_servers() {
        assert!(is_from_roblox("https://tr.rbxcdn.com/a/420/420/Hat/Png"));
        for url in [
            "http://tr.rbxcdn.com/a",
            "https://tr.rbxcdn.com.evil.example/a",
            "https://evil.example/.rbxcdn.com",
            "file:///etc/passwd",
        ] {
            assert!(!is_from_roblox(url));
        }
    }
}
