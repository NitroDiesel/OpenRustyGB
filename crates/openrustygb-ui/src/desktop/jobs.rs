//! Keep slow callbacks off the UI thread. Each window owns at most one operation.
use super::*;
use futures_channel::oneshot;
use std::thread::{self, JoinHandle};

enum Outcome {
    Devices(DeviceList),
    Profile(String, DeviceProfile),
    Saved(String, DeviceProfile),
    Names(Vec<String>),
    Plugins(crate::Scan),
    Rendered(effect::Clip),
    Sent,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Kind {
    Refresh,
    Preview,
    Save,
    Load,
    Scan,
    Render,
    List,
}

pub(super) struct Job {
    kind: Kind,
    started: Instant,
    worker: JoinHandle<()>,
    original: Lighting,
    mouse: MouseSetup,
}

type JobResult = Result<Outcome, String>;

// Keep blocking I/O off GPUI's executor. A single wakeup delivers the result,
// even when the worker finishes before GPUI starts awaiting the receiver.
fn spawn_job(
    job: impl FnOnce() -> JobResult + Send + 'static,
) -> io::Result<(JoinHandle<()>, oneshot::Receiver<JobResult>)> {
    let (send, receive) = oneshot::channel();
    let worker = thread::Builder::new()
        .name("desktop-operation".into())
        .spawn(move || {
            let _ = send.send(job());
        })?;
    Ok((worker, receive))
}

impl Drop for Desktop {
    fn drop(&mut self) {
        let Some(job) = self.work.take() else { return };
        match job.kind {
            Kind::Preview => {
                let _ = job.worker.join();
            }
            Kind::Save => {
                let start = Instant::now();
                while !job.worker.is_finished() && start.elapsed() < Duration::from_secs(2) {
                    thread::sleep(Duration::from_millis(10));
                }
            }
            _ => {}
        }
    }
}

impl Desktop {
    pub(super) fn busy(&self) -> bool {
        self.work.is_some() || self.playback.is_some()
    }

    /// The strip tracks the submitted colors even if the draft changes during playback.
    pub(super) fn preview_lighting(&self) -> Lighting {
        self.playback
            .map(|(_, light)| light)
            .or_else(|| {
                self.work
                    .as_ref()
                    .filter(|work| work.kind == Kind::Preview)
                    .map(|work| work.original)
            })
            .unwrap_or(self.lighting)
    }

    /// Time since the running preview started, in milliseconds.
    pub(super) fn preview_time(&self) -> Option<f32> {
        if let Some((start, _)) = self.playback {
            return Some(start.elapsed().as_secs_f32() * 1000.);
        }
        self.work
            .as_ref()
            .filter(|work| work.kind == Kind::Preview)
            // Editing the draft can change phase_start during a running preview.
            .map(|work| work.started.elapsed().as_secs_f32() * 1000.)
    }

    fn start(
        &mut self,
        kind: Kind,
        message: &str,
        cx: &mut Context<Self>,
        job: impl FnOnce() -> Result<Outcome, String> + Send + 'static,
    ) {
        if self.busy() {
            return;
        }
        let (worker, receive) = match spawn_job(job) {
            Ok(handles) => handles,
            Err(e) => {
                self.status = format!("Could not start operation. {e}");
                cx.notify();
                return;
            }
        };
        self.work = Some(Job {
            kind,
            started: Instant::now(),
            worker,
            original: self.lighting,
            mouse: self.setup,
        });
        self.status = message.into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = receive
                .await
                .unwrap_or_else(|_| Err("The background operation stopped unexpectedly.".into()));
            let _ = this.update(cx, |this, cx| this.finish(result, cx));
        })
        .detach();
    }

    fn finish(&mut self, result: JobResult, cx: &mut Context<Self>) {
        let Some(job) = self.work.take() else {
            return;
        };
        self.status = match result {
            Ok(Outcome::Devices(list)) => {
                let change = values::describe_change(&self.model.devices, &list.products);
                self.model.devices = list.products;
                self.model.inventory_failed = false;
                self.model.wheel_available = list.wheel_available;
                change
            }
            Ok(Outcome::Rendered(clip)) => {
                self.player = Some(cx.new(|_| effect::Player::new(clip, self.palette())));
                String::new()
            }
            Ok(Outcome::Plugins(scan)) => {
                self.model.set_scan(scan);
                format!(
                    "{} accepted, {} refused.",
                    self.model.plugins.len(),
                    self.model.refused.len()
                )
            }
            Ok(Outcome::Names(mut names)) => {
                names.sort_by_cached_key(|n| n.to_lowercase());
                self.names = names;
                self.catalog.reset(&self.names, &self.fields.filter);
                self.fetch_samples(cx);
                String::new()
            }
            Ok(Outcome::Profile(_, _))
                if self.lighting != job.original
                    || self.setup != job.mouse
                    || self.fields.unfinished() =>
            {
                "Your setup changed while loading. Select the profile again to replace it.".into()
            }
            Ok(Outcome::Profile(name, profile)) => {
                self.catalog.samples.insert(name.clone(), Some(profile));
                let light = profile.lighting;
                self.include_mouse = profile.mouse.is_some();
                self.current_scope = ProfileScope::of(profile);
                if let Some(mouse) = profile.mouse {
                    self.setup = mouse;
                    self.setup_baseline = mouse;
                    self.gear = gear::Gear::default();
                }
                self.lighting = light;
                self.studio.reset_edit();
                self.history.observe(light, false);
                self.baseline = light;
                self.current = Some(name);
                self.fields.reset_hex();
                self.phase_start = Instant::now();
                if profile.mouse.is_some() {
                    "Loaded lighting and mouse settings in the editor only.".into()
                } else {
                    "Loaded lighting. Your mouse settings are unchanged.".into()
                }
            }
            Ok(Outcome::Saved(name, profile)) => {
                if self.fields.name == name {
                    self.fields.name.clear();
                }
                self.names.push(name.clone());
                self.names.sort_by_cached_key(|n| n.to_lowercase());
                self.names.dedup();
                self.fields.filter.clear();
                self.catalog.index(&self.names, "");
                if let Some(index) = self.names.iter().position(|n| *n == name) {
                    self.catalog.show(index);
                }
                self.catalog.samples.insert(name.clone(), Some(profile));
                self.fetch_samples(cx);
                self.current = Some(name);
                self.baseline = profile.lighting;
                self.current_scope = ProfileScope::of(profile);
                if let Some(mouse) = profile.mouse {
                    self.setup_baseline = mouse;
                }
                if self.simulated() {
                    "Saved for this preview session only.".into()
                } else {
                    "Saved a new profile on this computer.".into()
                }
            }
            Ok(Outcome::Sent) => {
                "Three-second preview sent. No settings saved to the mouse.".into()
            }
            Err(error) => self.job_failure(job.kind, &error),
        };
        self.resume_library(cx);
        cx.notify();
    }

    fn job_failure(&mut self, kind: Kind, error: &str) -> String {
        if kind == Kind::List {
            self.names.clear();
            self.catalog.reset(&[], "");
        }
        if kind == Kind::Refresh {
            self.model.inventory_failed = true;
            self.model.wheel_available = false;
        }
        if kind == Kind::Scan {
            self.model.set_scan(crate::Scan {
                loaded: Vec::new(),
                refused: Vec::new(),
            });
        }
        format!("Could not finish. {}", clean_text(error))
    }

    pub(super) fn refresh(&mut self, cx: &mut Context<Self>) {
        if let Some(source) = self.source {
            self.start(Kind::Refresh, "Checking devices…", cx, move || {
                source().map(Outcome::Devices)
            });
        }
    }

    pub(super) fn can_preview(&self) -> bool {
        (self.simulated() || self.preview.is_some())
            && self.model.wheel_available
            && !self.model.inventory_failed
            && !self.comparing()
            && !self.busy()
            && !self.fields.unfinished()
            && self.lighting.is_valid()
    }

    pub(super) fn start_preview(&mut self, cx: &mut Context<Self>) {
        if !self.can_preview() {
            return;
        }
        if self.simulated() {
            self.phase_start = Instant::now();
            self.playback = Some((self.phase_start, self.lighting));
            self.status = "Playing on screen only.".into();
            cx.notify();
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(u64::from(studio::PREVIEW_MS)))
                    .await;
                let _ = this.update(cx, |this, cx| {
                    this.playback = None;
                    this.status.clear();
                    this.resume_library(cx);
                    cx.notify();
                });
            })
            .detach();
        } else if let Some(send) = self.preview {
            let light = self.lighting;
            self.phase_start = Instant::now();
            self.start(
                Kind::Preview,
                "Previewing for three seconds…",
                cx,
                move || send(light).map(|()| Outcome::Sent),
            );
        }
    }

    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        if self.busy() {
            self.catalog.reload_pending =
                self.work.as_ref().is_none_or(|job| job.kind != Kind::List);
            return;
        }
        if let Some(store) = self.profiles {
            self.start(Kind::List, "Reading profiles…", cx, move || {
                (store.list)().map(Outcome::Names)
            });
        }
    }

    // Switching tabs during a preview must not leave an apparently empty library.
    fn resume_library(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.catalog.reload_pending) && self.tab == Tab::Profiles {
            self.reload(cx);
        }
    }

    pub(super) fn save(&mut self, cx: &mut Context<Self>) {
        if !self.savable() {
            return;
        }
        if let Some(store) = self.profiles {
            let profile = self.profile_draft();
            let name = self.fields.name.clone();
            self.start(Kind::Save, "Saving profile…", cx, move || {
                (store.save)(&name, profile).map(|()| Outcome::Saved(name, profile))
            });
        }
    }

    pub(super) fn load(&mut self, name: String, cx: &mut Context<Self>) {
        if let Some(store) = self.profiles {
            self.start(Kind::Load, "Loading profile…", cx, move || {
                let profile = (store.load)(&name)?;
                if !profile.is_valid() {
                    return Err("This profile contains invalid settings.".into());
                }
                Ok(Outcome::Profile(name, profile))
            });
        }
    }

    pub(super) fn render_effect(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.busy() || self.tab != Tab::Plugins {
            return;
        }
        let Some(source) = self
            .model
            .plugins
            .get(index)
            .and_then(|entry| entry.effect.clone())
        else {
            return;
        };
        self.player = None;
        let color = self.lighting.color;
        self.start(
            Kind::Render,
            "Rendering 75 frames off screen…",
            cx,
            move || effect::render(&source, color).map(Outcome::Rendered),
        );
    }

    pub(super) fn scan(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        self.player = None;
        self.fields.path = path.to_string_lossy().into_owned();
        self.start(Kind::Scan, "Checking manifests…", cx, move || {
            scan_directory(&path)
                .map(Outcome::Plugins)
                .map_err(|e| e.to_string())
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{Outcome, spawn_job};

    #[test]
    fn a_fast_callback_leaves_the_result_for_the_next_frame() {
        let (worker, mut receive) =
            spawn_job(|| Ok(Outcome::Names(vec!["Aurora".into()]))).unwrap();
        worker.join().unwrap();
        assert!(
            matches!(receive.try_recv(), Ok(Some(Ok(Outcome::Names(items)))) if items == ["Aurora"])
        );
    }

    #[test]
    fn a_closed_window_does_not_interrupt_the_callback() {
        let (resume, wait) = std::sync::mpsc::channel();
        let (worker, receive) = spawn_job(move || {
            wait.recv().unwrap();
            Ok(Outcome::Sent)
        })
        .unwrap();
        drop(receive);
        resume.send(()).unwrap();
        worker.join().unwrap();
    }

    #[test]
    fn a_panicking_callback_closes_the_channel() {
        let (worker, mut receive) = spawn_job(|| panic!("simulated callback failure")).unwrap();
        assert!(worker.join().is_err());
        assert!(receive.try_recv().is_err());
    }
}
