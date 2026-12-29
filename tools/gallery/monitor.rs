//! 比較用のネイティブ画面。撮影時は先頭フレーム、通常起動時は 30 Hz の模擬入力。
#[path = "../../crates/embedded/examples/wvga/preview.rs"]
mod preview;
use densebench_core::paint::Primitive;
use preview::{Screen, signals::Scope};
use std::{rc::Rc, time::Instant};

pub struct Monitor<T> {
    model: Scope,
    start: Instant,
    paused: bool,
    mode: Screen,
    last: Option<u32>,
    items: Rc<[Primitive<T>]>,
}

impl<T: From<String>> Monitor<T> {
    pub fn new() -> Self {
        let capture = std::env::var("DBDS_GALLERY").ok();
        let mode = match capture.as_deref() {
            Some("imu") => Screen::Imu,
            Some("trace") => Screen::Trace,
            _ => Screen::Scope,
        };
        Self {
            model: Scope::new(),
            start: Instant::now(),
            paused: capture.is_some(),
            mode,
            last: None,
            items: Rc::default(),
        }
    }
    pub fn running(&self) -> bool {
        !self.paused
    }
    pub fn key(&mut self, key: &str) -> bool {
        match key {
            "1" => self.mode = Screen::Scope,
            "2" => self.mode = Screen::Imu,
            "3" => self.mode = Screen::Trace,
            "space" => {
                if self.paused {
                    self.start = Instant::now()
                        - std::time::Duration::from_secs_f64(
                            f64::from(self.last.unwrap_or(0)) / 30.,
                        );
                }
                self.paused = !self.paused;
                return true;
            }
            _ => return false,
        }
        self.last = None;
        self.start = Instant::now();
        true
    }
    pub fn commands(&mut self) -> Rc<[Primitive<T>]> {
        let tick = if self.paused {
            self.last.unwrap_or(0)
        } else {
            (self.start.elapsed().as_millis() * 30 / 1000) as u32
        };
        if self.last != Some(tick) {
            let mut items = Vec::with_capacity(self.items.len());
            self.mode.draw(&mut self.model, tick, |p| {
                items.push(p.map(|s| T::from(s.to_owned())))
            });
            self.items = items.into();
            self.last = Some(tick);
        }
        self.items.clone()
    }
}
