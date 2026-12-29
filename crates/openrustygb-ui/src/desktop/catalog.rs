//! Only read previews for the current page. Loading a profile always reads it again.
use super::{Desktop, DeviceProfile, Tab};
use gpui::Context;
use std::collections::HashMap;

const PAGE_SIZE: usize = 6;

#[derive(Default)]
pub(super) struct Catalog {
    // Parallel to the sorted profile names. Fold once when the list changes.
    folded: Vec<String>,
    matches: Vec<usize>,
    page: usize,
    loading: bool,
    pub(super) reload_pending: bool,
    revision: u64,
    pub(super) samples: HashMap<String, Option<DeviceProfile>>,
}

impl Catalog {
    pub(super) fn reset(&mut self, names: &[String], query: &str) {
        self.revision = self.revision.wrapping_add(1);
        self.samples.clear();
        self.index(names, query);
    }

    pub(super) fn index(&mut self, names: &[String], query: &str) {
        self.folded = names.iter().map(|name| name.to_lowercase()).collect();
        self.search(query);
    }

    pub(super) fn taken(&self, name: &str) -> bool {
        self.folded.binary_search(&name.to_lowercase()).is_ok()
    }

    pub(super) fn search(&mut self, query: &str) {
        let folded = query.to_lowercase();
        let words: Vec<_> = folded.split_whitespace().collect();
        self.matches.clear();
        self.matches.extend(
            self.folded
                .iter()
                .enumerate()
                .filter(|(_, name)| words.iter().all(|word| name.contains(word)))
                .map(|(index, _)| index),
        );
        self.page = 0;
    }

    pub(super) fn visible(&self) -> &[usize] {
        self.matches
            .chunks(PAGE_SIZE)
            .nth(self.page)
            .unwrap_or_default()
    }

    pub(super) fn position(&self) -> (usize, usize) {
        (self.page + 1, self.matches.len().div_ceil(PAGE_SIZE))
    }

    pub(super) fn single_result(&self) -> Option<usize> {
        match self.matches.as_slice() {
            [index] => Some(*index),
            _ => None,
        }
    }

    fn finish_batch(&mut self, revision: u64, samples: Vec<(String, Option<DeviceProfile>)>) {
        self.loading = false;
        if self.revision == revision {
            for (name, sample) in samples {
                // An explicit load made while reading thumbnails takes precedence.
                self.samples.entry(name).or_insert(sample);
            }
        }
    }

    pub(super) fn show(&mut self, index: usize) {
        if let Some(offset) = self.matches.iter().position(|&i| i == index) {
            self.page = offset / PAGE_SIZE;
        }
    }

    fn missing(&self, names: &[String]) -> Vec<String> {
        self.visible()
            .iter()
            .map(|&i| &names[i])
            .filter(|name| !self.samples.contains_key(*name))
            .cloned()
            .collect()
    }
}

impl Desktop {
    pub(super) fn change_page(&mut self, page: usize, cx: &mut Context<Self>) {
        let (_, count) = self.catalog.position();
        if (1..=count).contains(&page) {
            self.catalog.page = page - 1;
            self.fetch_samples(cx);
            cx.notify();
        }
    }

    // One bounded batch at a time, even during rapid typing. A refresh invalidates
    // in-flight results. Invalid rows still have a Load action with a specific error.
    pub(super) fn fetch_samples(&mut self, cx: &mut Context<Self>) {
        let Some(store) = self.profiles else { return };
        if self.catalog.loading || self.tab != Tab::Profiles {
            return;
        }
        let missing = self.catalog.missing(&self.names);
        if missing.is_empty() {
            return;
        }
        self.catalog.loading = true;
        let revision = self.catalog.revision;
        let read = cx.background_executor().spawn(async move {
            missing
                .into_iter()
                .map(|name| {
                    let sample = (store.load)(&name).ok().filter(|light| light.is_valid());
                    (name, sample)
                })
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let batch = read.await;
            let _ = this.update(cx, |ui, cx| {
                ui.catalog.finish_batch(revision, batch);
                ui.fetch_samples(cx);
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::{Catalog, PAGE_SIZE};
    use openrustygb_domain::Lighting;

    #[test]
    fn thumbnails_cannot_replace_a_fresh_load_or_survive_a_reload() {
        let mut catalog = Catalog::default();
        let loaded = Some(Lighting::solid([34, 0, 255]).into());
        catalog.samples.insert("A".into(), loaded);
        catalog.finish_batch(0, vec![("A".into(), None)]);
        assert_eq!(catalog.samples["A"], loaded);
        catalog.reset(&[], "");
        catalog.finish_batch(0, vec![("A".into(), loaded)]);
        assert!(catalog.samples.is_empty());
    }

    #[test]
    fn only_visible_profiles_are_read_and_refresh_retries_bad_files() {
        let names: Vec<_> = (0..4096).map(|i| format!("Scene {i}")).collect();
        let mut catalog = Catalog::default();
        catalog.reset(&names, "");
        assert_eq!(catalog.missing(&names).len(), PAGE_SIZE);
        catalog.show(4095);
        assert_eq!(catalog.visible(), [4092, 4093, 4094, 4095]);
        catalog.search("4095 SCENE");
        assert_eq!(catalog.visible(), [4095]);
        assert_eq!(catalog.single_result(), Some(4095));
        catalog.index(&names[..7], "");
        catalog.show(6);
        assert_eq!(catalog.visible(), [6]);
        assert_eq!(catalog.single_result(), None);
        catalog.index(&names, "4095");
        catalog.samples.insert(names[4095].clone(), None);
        assert_eq!(catalog.missing(&names), Vec::<String>::new());
        catalog.reset(&names, "4095");
        assert_eq!(catalog.missing(&names), ["Scene 4095"]);
        catalog.search("absent");
        assert_eq!(catalog.visible(), &[] as &[usize]);
        catalog.index(&["Arctic".into(), "Été".into()], "été");
        assert!(catalog.taken("ÉTÉ"));
        assert_eq!(catalog.single_result(), Some(1));
    }
}
