// SPDX-FileCopyrightText: 2026 ManyUI-rs contributors
// SPDX-License-Identifier: MIT

//! The controller's part of layout regions (MUI-070 §5, §6): F6 and Tab
//! between regions with the memory of LR-19, a region shown read-only
//! (LR-18), the reveal rule (LR-20), the splitters' keys, drags and
//! intents (LR-26 to LR-31), and the scroll of each region's pane. See the
//! module's documentation of [`super`].

use manyui_core::{Document, RegionRole, SplitHint, SplitIntent};
use manyui_gate::Controller;

use super::{RasterController, RasterKey, RasterOutcome, SplitMove, Target, Zone};
use crate::regions::{
    self, default_pixels, Arrangement, Drawn, Frame, Place, Region, SideBySide, Split, Splitter,
    SPLIT_STEP,
};

/// The zone that last had the focus in a region (LR-19), and the choice
/// it was on when it was the choices.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Remembered {
    zone: Zone,
    choice: Option<String>,
}

/// What the controller keeps of the layout regions of its screen.
#[derive(Clone, Debug, Default)]
pub(super) struct RegionState {
    /// The regions' group IDs in document order; empty without regions.
    ids: Vec<String>,
    /// Per region, then the footer: the zone that last had the focus there
    /// (LR-19).
    memory: Vec<Option<Remembered>>,
    /// Per region, then the body drawn whole (stacked): its pane's scroll
    /// offset.
    offsets: Vec<u32>,
    /// The pane the controller's offset scrolls, as `offsets` indexes it.
    pane: usize,
    /// The focus moved into another region and no frame has drawn it yet:
    /// only moves act (LR-20).
    unrevealed: bool,
    /// The renderer's split of each `Navigation` and `Aside` (LR-26, LR-28).
    splits: Vec<Split>,
    /// The hints of the document last followed, to follow a changed one.
    hints: Vec<(String, Option<SplitHint>)>,
    /// What the last frame laid out drew of the regions.
    drawn: Option<Drawn>,
    /// The zone a splitter was focused from: Tab goes back to it (LR-30).
    splitter_from: Option<Zone>,
    /// The region whose splitter a press holds, and whether it moved.
    drag: Option<(usize, bool)>,
}

impl RegionState {
    /// The state of a new screen: no memory, every pane at the top, the
    /// host's hints followed.
    pub(super) fn new(document: &Document) -> Self {
        let ids: Vec<String> = regions::ordered(document)
            .iter()
            .map(|region| region.id.to_owned())
            .collect();
        let count = ids.len();
        let slots = if count == 0 { 0 } else { count + 1 };
        let mut state = Self {
            memory: vec![None; slots],
            offsets: vec![0; slots],
            pane: count,
            ids,
            ..Self::default()
        };
        regions::follow_splits(&mut state.splits, &mut state.hints, document);
        state
    }

    /// Whether `region` is a region of the screen.
    pub(super) fn has(&self, region: usize) -> bool {
        region < self.ids.len()
    }
}

/// The index of `place` in F6's order: a region, then the footer.
fn index_in(place: Place, regions: &[Region<'_>]) -> Option<usize> {
    regions::index_of(place, regions.len())
}

/// The index of the region, or footer, holding `id`.
fn region_of(document: &Document, regions: &[Region<'_>], id: &str) -> Option<usize> {
    index_in(regions::place_of(document, regions, id), regions)
}

/// The index of `Main`.
fn main_of(regions: &[Region<'_>]) -> usize {
    regions
        .iter()
        .position(|region| region.role == RegionRole::Main)
        .unwrap_or(0)
}

impl RasterController {
    /// Whether the screen followed has layout regions.
    pub(super) fn has_regions(&self) -> bool {
        !self.regions.ids.is_empty()
    }

    /// Follow `document`'s regions (MUI-070): a region shown read-only or a
    /// splitter keeps the focus while the document still holds its region,
    /// else the focus goes back to `Main` (LR-18); a split hint that changed
    /// from the document followed before is taken, every other split kept
    /// (LR-28).
    pub(super) fn follow_regions(&mut self, document: &Document) {
        let ordered = regions::ordered(document);
        let ids: Vec<String> = ordered.iter().map(|region| region.id.to_owned()).collect();
        if ids != self.regions.ids {
            let before = std::mem::take(&mut self.regions.ids);
            let moved = |index: usize| {
                let id = before.get(index)?;
                ids.iter().position(|other| other == id)
            };
            let zone = match self.zone {
                Zone::Region(index) => Some(moved(index).map(Zone::Region)),
                Zone::Splitter(index) => Some(moved(index).map(Zone::Splitter)),
                _ => None,
            };
            let count = ids.len();
            let slots = if count == 0 { 0 } else { count + 1 };
            self.regions.memory = vec![None; slots];
            self.regions.offsets = vec![0; slots];
            self.regions.pane = count;
            self.regions.drawn = None;
            self.regions.drag = None;
            self.regions.ids = ids;
            match zone {
                Some(Some(zone)) => self.zone = zone,
                Some(None) => {
                    self.zone = Zone::Choices;
                    self.enter_main(document, &ordered);
                }
                None => {}
            }
        }
        if regions::follow_splits(&mut self.regions.splits, &mut self.regions.hints, document) {
            self.regions.drag = None;
        }
    }

    /// The focus to `Main`'s zone that last had it, else its first, else
    /// `Main` shown read-only; shown before a key acts there (LR-20).
    fn enter_main(&mut self, document: &Document, ordered: &[Region<'_>]) {
        if ordered.is_empty() {
            return;
        }
        let main = main_of(ordered);
        let stops = self.region_stops(document, ordered, main);
        let stop = self.stop_to_enter(main, &stops);
        self.go_to(document, ordered, main, stop);
    }

    /// The arrangement of the next frame (MUI-070 §4) on a canvas
    /// `canvas_w` pixels wide at `factor` canvas pixels per logical pixel,
    /// under `rule`: `None` on a screen without regions.
    pub(crate) fn region_frame(
        &self,
        document: &Document,
        rule: SideBySide,
        canvas_w: u32,
        factor: f32,
    ) -> Option<Frame> {
        if !self.has_regions() {
            return None;
        }
        let ordered = regions::ordered(document);
        if ordered.is_empty() {
            return None;
        }
        let factor = factor.max(0.25);
        let width = (canvas_w as f32 / factor).floor() as u32;
        let place = self.focus_place(document, &ordered);
        let arrangement = if document.requires_full_view() {
            Arrangement::Stacked
        } else {
            let splits = &self.regions.splits;
            regions::arrange(document, &ordered, rule, width, place, splits)
        };
        let (marked, splitter) = match (self.zone, place) {
            (Zone::Splitter(region), _) => (None, Some(region)),
            (_, Place::Region(region)) => (Some(region), None),
            _ => (None, None),
        };
        Some(Frame {
            arrangement,
            marked,
            splitter,
            rule,
            factor,
        })
    }

    /// The frame being laid out scrolls the pane `key` with the
    /// controller's offset: the pane scrolled before keeps its own.
    pub(crate) fn enter_pane(&mut self, key: usize) {
        if !self.has_regions() || key == self.regions.pane {
            return;
        }
        if let Some(slot) = self.regions.offsets.get_mut(self.regions.pane) {
            *slot = self.offset;
        }
        self.offset = self.regions.offsets.get(key).copied().unwrap_or(0);
        self.regions.pane = key;
    }

    /// The scroll offset the pane of `region` had.
    pub(crate) fn pane_offset(&self, region: usize) -> u32 {
        self.regions.offsets.get(region).copied().unwrap_or(0)
    }

    /// Whether a region is shown read-only or a splitter has the focus:
    /// Enter acts on no choice (LR-18).
    pub(crate) fn region_unfocused(&self) -> bool {
        matches!(self.zone, Zone::Splitter(_) | Zone::Region(_))
    }

    /// Record what a frame laid out with this state drew of the regions,
    /// and each other pane's offset: once it draws the region the focus
    /// moved into, keys act there again (LR-20).
    pub(crate) fn regions_drawn(
        &mut self,
        document: &Document,
        drawn: Option<Drawn>,
        offsets: impl Iterator<Item = (usize, u32)>,
    ) {
        if !self.has_regions() {
            // A screen without regions shows its focus with every frame:
            // the host's initial focus may act from now on (MUI-075 IF-19).
            self.regions.unrevealed = false;
            return;
        }
        for (region, offset) in offsets {
            if let Some(slot) = self.regions.offsets.get_mut(region) {
                *slot = offset;
            }
        }
        if let Some(slot) = self.regions.offsets.get_mut(self.regions.pane) {
            *slot = self.offset;
        }
        if let Some(drawn) = &drawn {
            let ordered = regions::ordered(document);
            let shown = match index_in(self.focus_place(document, &ordered), &ordered) {
                Some(index) if index < ordered.len() => drawn.shown.contains(&index),
                // The footer, OK and Back are always drawn.
                _ => true,
            };
            if shown {
                self.regions.unrevealed = false;
            }
        }
        self.regions.drawn = drawn;
    }

    /// A new screen starts on the host's initial focus (MUI-075): the
    /// region holding it is the active one, and LR-19's memory starts with
    /// it as that region's last zone, the footer's for a zone of the
    /// footer, the other regions' empty (IF-17); the frame shows that
    /// region, one at a time too (IF-16, LR-21). Arriving there acts on
    /// nothing: only moves act until a frame has drawn it, on a screen
    /// without regions too (IF-19, LR-20).
    pub(super) fn start_on_mark(&mut self, document: &Document) {
        self.regions.unrevealed = true;
        if !self.has_regions() {
            return;
        }
        let ordered = regions::ordered(document);
        if let Some(region) = self.focus_region(document, &ordered) {
            self.remember(region);
        }
    }

    /// The keys that act while the focus is where no frame has drawn it
    /// (LR-20, IF-19): F6, Tab, Cancel and Interrupt move or leave, a
    /// press only focuses; `None` for a key that keeps its meaning.
    fn unrevealed_key(&mut self, document: &Document, key: &RasterKey) -> Option<RasterOutcome> {
        if !self.regions.unrevealed {
            return None;
        }
        match key {
            RasterKey::NextRegion
            | RasterKey::PreviousRegion
            | RasterKey::NextZone
            | RasterKey::PreviousZone
            | RasterKey::Cancel
            | RasterKey::Interrupt
            | RasterKey::Point(_) => None,
            RasterKey::Press(target) => Some(
                self.point(document, *target)
                    .unwrap_or(RasterOutcome::Continue),
            ),
            _ => Some(RasterOutcome::Continue),
        }
    }

    /// Where the focus is: the region shown read-only, or that of a
    /// splitter, is its region.
    fn focus_place(&self, document: &Document, ordered: &[Region<'_>]) -> Place {
        let id = match self.zone {
            Zone::Region(region) | Zone::Splitter(region) => return Place::Region(region),
            Zone::Back | Zone::Ok => return Place::Footer,
            Zone::Collection(c) => self.collections.get(c).map(|focus| focus.widget()),
            Zone::Entry(at) => self.entries.get(at).map(|entry| entry.id.as_str()),
            Zone::Choices => self.focused_choice(),
        };
        match id {
            Some(id) => regions::place_of(document, ordered, id),
            None => Place::Nowhere,
        }
    }

    /// The region, or the footer, holding the focus, in F6's order; `None`
    /// while a region is shown read-only or a splitter has the focus.
    fn focus_region(&self, document: &Document, ordered: &[Region<'_>]) -> Option<usize> {
        if self.region_unfocused() {
            return None;
        }
        index_in(self.focus_place(document, ordered), ordered)
    }

    /// The focus zones of `region` (`ordered.len()` for the footer) in Tab
    /// order, as MUI-022 orders those of a screen: its trees, tables and
    /// tiles, its enabled text entries, its choices when one is enabled,
    /// then, in the footer, Back and OK.
    fn region_stops(
        &self,
        document: &Document,
        ordered: &[Region<'_>],
        region: usize,
    ) -> Vec<Zone> {
        let here = |id: &str| region_of(document, ordered, id) == Some(region);
        let mut stops = Vec::new();
        for (c, focus) in self.collections.iter().enumerate() {
            if here(focus.widget()) {
                stops.push(Zone::Collection(c));
            }
        }
        for (at, entry) in self.entries.iter().enumerate() {
            if here(&entry.id) {
                stops.push(Zone::Entry(at));
            }
        }
        let choices = &self.screen.choices;
        if choices
            .iter()
            .any(|choice| choice.enabled && here(&choice.id))
        {
            stops.push(Zone::Choices);
        }
        if region == ordered.len() {
            if self.back {
                stops.push(Zone::Back);
            }
            if self.ok {
                stops.push(Zone::Ok);
            }
        }
        stops
    }

    /// Keep the zone with the focus as the one to go back to in `region`
    /// (LR-19).
    fn remember(&mut self, region: usize) {
        let remembered = match self.zone {
            Zone::Region(_) | Zone::Splitter(_) => return,
            Zone::Choices => Remembered {
                zone: Zone::Choices,
                choice: self.focused_choice().map(str::to_owned),
            },
            zone => Remembered { zone, choice: None },
        };
        if let Some(slot) = self.regions.memory.get_mut(region) {
            *slot = Some(remembered);
        }
    }

    /// The zone to focus on entering `region`, whose zones are `stops`: the
    /// one that last had the focus there (LR-19), else its first; `None`
    /// without zones.
    fn stop_to_enter(&self, region: usize, stops: &[Zone]) -> Option<Zone> {
        let first = *stops.first()?;
        let remembered = self
            .regions
            .memory
            .get(region)
            .and_then(Option::as_ref)
            .map(|remembered| remembered.zone);
        match remembered {
            Some(zone) if stops.contains(&zone) => Some(zone),
            _ => Some(first),
        }
    }

    /// Focus `stop` of `region`. Its choices are entered on the selected
    /// choice when it is one of them, else on the one that last had the
    /// focus there (LR-19), else on the first enabled one.
    fn enter(&mut self, document: &Document, ordered: &[Region<'_>], region: usize, stop: Zone) {
        if stop == Zone::Choices {
            let selected = {
                let choices = &self.screen.choices;
                let here = |index: &usize| {
                    choices.get(*index).is_some_and(|choice| {
                        choice.enabled && region_of(document, ordered, &choice.id) == Some(region)
                    })
                };
                let remembered = self
                    .regions
                    .memory
                    .get(region)
                    .and_then(Option::as_ref)
                    .and_then(|remembered| remembered.choice.as_deref())
                    .and_then(|id| choices.iter().position(|choice| choice.id == id));
                let current = self.selected.filter(here);
                let first = (0..choices.len()).find(here);
                current.or(remembered.filter(here)).or(first)
            };
            self.selected = selected;
        }
        self.zone = stop;
        self.reveal = true;
    }

    /// Move into `region`: focus `stop`, or show it read-only without one;
    /// either way the next frame draws it before a key acts there (LR-20).
    fn go_to(
        &mut self,
        document: &Document,
        ordered: &[Region<'_>],
        region: usize,
        stop: Option<Zone>,
    ) {
        self.regions.splitter_from = None;
        match stop {
            Some(stop) => self.enter(document, ordered, region, stop),
            None => {
                self.zone = Zone::Region(region);
                self.reveal = true;
            }
        }
        self.regions.unrevealed = true;
    }

    /// F6 and Shift+F6 (LR-18, LR-19, LR-22): the focus to the next region,
    /// or the previous one, that has a focus zone, in document order, the
    /// footer last, wrapping around; a region with none is skipped where it
    /// is drawn, and shown read-only where the frame on screen collapsed it
    /// into the region bar.
    fn next_region(&mut self, document: &Document, forward: bool) {
        let ordered = regions::ordered(document);
        if ordered.is_empty() {
            return;
        }
        let count = ordered.len() + 1;
        let current = self.focus_region(document, &ordered);
        let from = match self.zone {
            Zone::Region(region) | Zone::Splitter(region) => region,
            _ => current.unwrap_or_else(|| main_of(&ordered)),
        };
        let collapsed = self
            .regions
            .drawn
            .as_ref()
            .map(|drawn| drawn.collapsed.clone())
            .unwrap_or_default();
        for step in 1..count {
            let region = if forward {
                (from + step) % count
            } else {
                (from + count - step) % count
            };
            let stops = self.region_stops(document, &ordered, region);
            let stop = self.stop_to_enter(region, &stops);
            if stop.is_none() && !collapsed.contains(&region) {
                continue;
            }
            if let Some(current) = current {
                self.remember(current);
            }
            self.go_to(document, &ordered, region, stop);
            return;
        }
    }

    /// Tab and Shift+Tab (LR-23): through every focus zone in document
    /// order, region by region, the footer last, wrapping around; `false`
    /// with fewer than two zones, where Tab does what it did.
    fn region_tab(&mut self, document: &Document, forward: bool) -> bool {
        let ordered = regions::ordered(document);
        let stops: Vec<(usize, Zone)> = (0..=ordered.len())
            .flat_map(|region| {
                let stops = self.region_stops(document, &ordered, region);
                stops.into_iter().map(move |stop| (region, stop))
            })
            .collect();
        if stops.len() < 2 {
            return false;
        }
        let region = self.focus_region(document, &ordered);
        let current = stops
            .iter()
            .position(|&(at, stop)| stop == self.zone && Some(at) == region);
        let count = stops.len();
        let next = match current {
            Some(at) if forward => (at + 1) % count,
            Some(at) => (at + count - 1) % count,
            None if forward => 0,
            None => count - 1,
        };
        let (next_region, stop) = stops[next];
        if region != Some(next_region) {
            if let Some(region) = region {
                self.remember(region);
            }
            self.regions.unrevealed = true;
        }
        self.enter(document, &ordered, next_region, stop);
        true
    }

    /// Up and Down on the choices of a screen with regions: the previous
    /// or next enabled choice of the same region, without wrapping, so that
    /// they never move the focus into a region the frame does not show.
    /// `false` without a selected choice.
    fn step_choice(&mut self, document: &Document, forward: bool) -> bool {
        let Some(current) = self.selected else {
            return false;
        };
        let ordered = regions::ordered(document);
        let next = {
            let choices = &self.screen.choices;
            let Some(choice) = choices.get(current) else {
                return false;
            };
            let region = region_of(document, &ordered, &choice.id);
            let here = |index: &usize| {
                choices.get(*index).is_some_and(|choice| {
                    choice.enabled && region_of(document, &ordered, &choice.id) == region
                })
            };
            if forward {
                (current + 1..choices.len()).find(here)
            } else {
                (0..current).rev().find(here)
            }
        };
        if let Some(next) = next {
            self.selected = Some(next);
            self.choose_cursor();
        }
        self.reveal = true;
        true
    }

    /// A key while `shown` is shown read-only (LR-18): F6 and Shift+F6
    /// move on; Tab and Shift+Tab go to the next, or previous, focus zone in
    /// another region; the scroll keys scroll it; a press focuses what it
    /// is on; every other key acts on nothing.
    fn viewing_key(&mut self, document: &Document, shown: usize, key: &RasterKey) -> RasterOutcome {
        match key {
            RasterKey::NextRegion | RasterKey::PreviousRegion => {
                self.next_region(document, matches!(key, RasterKey::NextRegion));
            }
            RasterKey::NextZone | RasterKey::PreviousZone => {
                let forward = matches!(key, RasterKey::NextZone);
                let ordered = regions::ordered(document);
                let count = ordered.len() + 1;
                for step in 1..count {
                    let region = if forward {
                        (shown + step) % count
                    } else {
                        (shown + count - step) % count
                    };
                    let all = self.region_stops(document, &ordered, region);
                    let stop = if forward { all.first() } else { all.last() };
                    if let Some(&stop) = stop {
                        self.go_to(document, &ordered, region, Some(stop));
                        break;
                    }
                }
            }
            RasterKey::Previous
            | RasterKey::Next
            | RasterKey::LineUp
            | RasterKey::LineDown
            | RasterKey::PageUp
            | RasterKey::PageDown
            | RasterKey::Top
            | RasterKey::Bottom => self.scroll_key(key),
            RasterKey::Point(target) | RasterKey::Press(target) => {
                return self
                    .point(document, *target)
                    .unwrap_or(RasterOutcome::Continue);
            }
            _ => {}
        }
        RasterOutcome::Continue
    }

    /// The splitter of `region` as the last frame drew it.
    fn drawn_splitter(&self, region: usize) -> Option<Splitter> {
        let drawn = self.regions.drawn.as_ref()?;
        drawn
            .splitters
            .iter()
            .find(|splitter| splitter.region == region)
            .copied()
    }

    /// A press on the splitter of `region`: it takes the focus and the
    /// drag starts (LR-30).
    fn focus_splitter(&mut self, region: usize) -> RasterOutcome {
        if self.drawn_splitter(region).is_none() {
            return RasterOutcome::Continue;
        }
        if !self.region_unfocused() {
            self.regions.splitter_from = Some(self.zone);
        }
        self.zone = Zone::Splitter(region);
        self.regions.drag = Some((region, false));
        RasterOutcome::Continue
    }

    /// Leave the splitter for the zone it was focused from, else `Main`;
    /// never into `avoid`, a region being collapsed (LR-13).
    fn leave_splitter(&mut self, document: &Document, avoid: Option<usize>) {
        let ordered = regions::ordered(document);
        let from = self.regions.splitter_from.take();
        self.regions.drag = None;
        match from.filter(|zone| self.has(*zone)) {
            Some(zone) => {
                self.zone = zone;
                self.reveal = true;
                if avoid.is_some() && self.focus_region(document, &ordered) == avoid {
                    self.enter_main(document, &ordered);
                }
            }
            None => {
                self.zone = Zone::Choices;
                self.enter_main(document, &ordered);
            }
        }
    }

    /// A key while the splitter of `region` has the focus (LR-30): Left and
    /// Right move it as it moves on the canvas, Enter and a double click
    /// collapse its region, Tab goes back where the focus came from, F6
    /// moves on, a press elsewhere focuses what it is on.
    fn splitter_key(
        &mut self,
        document: &Document,
        region: usize,
        key: &RasterKey,
    ) -> RasterOutcome {
        match key {
            RasterKey::Left | RasterKey::Right => {
                let towards = match key {
                    RasterKey::Right => 1,
                    _ => -1,
                };
                let Some(splitter) = self.drawn_splitter(region) else {
                    return RasterOutcome::Continue;
                };
                let pixels = splitter.pixels_by(towards);
                self.set_pixels(region, pixels);
                self.split_intent(document, region, pixels, false)
            }
            RasterKey::Activate | RasterKey::Press(Target::Splitter(_)) => {
                self.collapse(document, region)
            }
            RasterKey::NextZone | RasterKey::PreviousZone => {
                self.leave_splitter(document, None);
                RasterOutcome::Continue
            }
            RasterKey::NextRegion | RasterKey::PreviousRegion => {
                self.next_region(document, matches!(key, RasterKey::NextRegion));
                RasterOutcome::Continue
            }
            RasterKey::Point(target) | RasterKey::Press(target) => {
                self.regions.splitter_from = None;
                self.regions.drag = None;
                self.point(document, *target)
                    .unwrap_or(RasterOutcome::Continue)
            }
            _ => RasterOutcome::Continue,
        }
    }

    /// Collapse the region of the focused splitter (LR-31), the focus going
    /// back where it came from, outside that region; its width is kept to
    /// restore it.
    fn collapse(&mut self, document: &Document, region: usize) -> RasterOutcome {
        let pixels = self
            .drawn_splitter(region)
            .map(|splitter| splitter.pixels)
            .or_else(|| self.split_of(region).and_then(|split| split.pixels));
        let Some(id) = self.regions.ids.get(region).cloned() else {
            return RasterOutcome::Continue;
        };
        let Some(split) = self
            .regions
            .splits
            .iter_mut()
            .find(|split| split.region == id)
        else {
            return RasterOutcome::Continue;
        };
        split.collapsed = true;
        let pixels = pixels.unwrap_or(1).max(1);
        split.pixels = Some(pixels);
        self.leave_splitter(document, Some(region));
        self.split_intent(document, region, pixels, true)
    }

    /// The renderer's split of `region`.
    fn split_of(&self, region: usize) -> Option<&Split> {
        let id = self.regions.ids.get(region)?;
        let splits = &self.regions.splits;
        splits.iter().find(|split| split.region == *id)
    }

    /// `region` takes `pixels` and is no longer collapsed: renderer state
    /// (LR-26).
    fn set_pixels(&mut self, region: usize, pixels: u16) {
        let Some(id) = self.regions.ids.get(region) else {
            return;
        };
        if let Some(split) = self
            .regions
            .splits
            .iter_mut()
            .find(|split| split.region == *id)
        {
            split.pixels = Some(pixels);
            split.collapsed = false;
        }
    }

    /// The intent of a move of `region`'s splitter, checked against
    /// `document`, the one shown (LR-27); nothing when it refuses it.
    fn split_intent(
        &self,
        document: &Document,
        region: usize,
        pixels: u16,
        collapsed: bool,
    ) -> RasterOutcome {
        let Some(id) = self.regions.ids.get(region) else {
            return RasterOutcome::Continue;
        };
        let intent = SplitIntent {
            screen_id: document.screen_id().to_owned(),
            revision: document.revision(),
            region: id.clone(),
            pixels,
            collapsed,
        };
        match document.check_split_intent(&intent) {
            Ok(()) => RasterOutcome::Split(intent),
            Err(_) => RasterOutcome::Continue,
        }
    }

    /// A move of a splitter (LR-26 to LR-30): a drag follows the pointer
    /// as renderer state and gives its intent once, when it ends, if the
    /// splitter moved; assistive technology's moves give theirs at once.
    fn split_move(&mut self, document: &Document, movement: SplitMove) -> RasterOutcome {
        match movement {
            SplitMove::Drag(x) => {
                let Some((region, _)) = self.regions.drag else {
                    return RasterOutcome::Continue;
                };
                let Some(splitter) = self.drawn_splitter(region) else {
                    return RasterOutcome::Continue;
                };
                self.set_pixels(region, splitter.pixels_at(x));
                self.regions.drag = Some((region, true));
                RasterOutcome::Continue
            }
            SplitMove::Drop(x) => {
                let Some((region, moved)) = self.regions.drag.take() else {
                    return RasterOutcome::Continue;
                };
                let Some(splitter) = self.drawn_splitter(region).filter(|_| moved) else {
                    return RasterOutcome::Continue;
                };
                let pixels = splitter.pixels_at(x);
                self.set_pixels(region, pixels);
                self.split_intent(document, region, pixels, false)
            }
            SplitMove::Set { region, pixels } => {
                let Some(splitter) = self.drawn_splitter(region) else {
                    return RasterOutcome::Continue;
                };
                let pixels = splitter.clamp(pixels);
                self.set_pixels(region, pixels);
                self.split_intent(document, region, pixels, false)
            }
            SplitMove::Step { region, larger } => {
                let Some(splitter) = self.drawn_splitter(region) else {
                    return RasterOutcome::Continue;
                };
                let pixels = if larger {
                    splitter.pixels.saturating_add(SPLIT_STEP)
                } else {
                    splitter.pixels.saturating_sub(SPLIT_STEP)
                };
                let pixels = splitter.clamp(pixels);
                self.set_pixels(region, pixels);
                self.split_intent(document, region, pixels, false)
            }
        }
    }

    /// A release on the region bar's button of `region` (LR-12, LR-31):
    /// the region is shown, and its focus zone that last had the focus, or
    /// its first, focused; a region the person collapsed is restored, with
    /// its intent. It acts on nothing in the region.
    fn show_region(&mut self, document: &Document, region: usize) -> RasterOutcome {
        let ordered = regions::ordered(document);
        let Some(shown) = ordered.get(region) else {
            return RasterOutcome::Continue;
        };
        let role = shown.role;
        let restored = self
            .split_of(region)
            .filter(|split| split.collapsed)
            .map(|split| split.pixels.unwrap_or_else(|| default_pixels(role)));
        let outcome = match restored {
            Some(pixels) => {
                self.set_pixels(region, pixels);
                self.split_intent(document, region, pixels, false)
            }
            None => RasterOutcome::Continue,
        };
        let current = self.focus_region(document, &ordered);
        if current != Some(region) {
            if let Some(current) = current {
                self.remember(current);
            }
            let stops = self.region_stops(document, &ordered, region);
            let stop = self.stop_to_enter(region, &stops);
            self.go_to(document, &ordered, region, stop);
        }
        outcome
    }

    /// The host's focus put the cursor on a choice of another region than
    /// `before`'s, while the choices have the focus: shown before a key
    /// acts there (LR-20).
    pub(super) fn choice_moved_region(&mut self, document: &Document, before: Option<&str>) {
        if !self.has_regions() || self.zone != Zone::Choices {
            return;
        }
        let ordered = regions::ordered(document);
        let after = self
            .focused_choice()
            .map(|id| region_of(document, &ordered, id));
        let before = before.map(|id| region_of(document, &ordered, id));
        if after.is_some() && after != before {
            self.regions.unrevealed = true;
            self.reveal = true;
        }
    }

    /// The keys of layout regions (MUI-070), before any other: a splitter's
    /// moves, presses on a splitter and on the region bar, the reveal rule
    /// (LR-20), a region shown read-only, a focused splitter, F6, Tab
    /// across regions and Up and Down within one. `None` for a key that
    /// keeps its meaning.
    pub(super) fn region_key(
        &mut self,
        document: &Document,
        key: &RasterKey,
    ) -> Option<RasterOutcome> {
        if let RasterKey::Split(movement) = key {
            return Some(self.split_move(document, *movement));
        }
        if !self.has_regions() {
            // The host's initial focus, before a frame has drawn it (IF-19).
            if let Some(outcome) = self.unrevealed_key(document, key) {
                return Some(outcome);
            }
            // F6 does nothing on a screen without regions.
            let region = matches!(key, RasterKey::NextRegion | RasterKey::PreviousRegion);
            return region.then_some(RasterOutcome::Continue);
        }
        match key {
            RasterKey::Cancel | RasterKey::Interrupt => return None,
            RasterKey::Point(Target::Splitter(region)) => {
                return Some(self.focus_splitter(*region));
            }
            RasterKey::Press(Target::Splitter(region)) if self.zone != Zone::Splitter(*region) => {
                return Some(self.focus_splitter(*region));
            }
            // The press of a click on the region bar: its release acts.
            RasterKey::Point(Target::Region(_)) => return Some(RasterOutcome::Continue),
            RasterKey::Press(Target::Region(region)) => {
                return Some(self.show_region(document, *region));
            }
            _ => {}
        }
        // Moved into a region no frame has drawn yet: only moves act, and a
        // press only focuses (LR-20).
        if let Some(outcome) = self.unrevealed_key(document, key) {
            return Some(outcome);
        }
        match self.zone {
            Zone::Region(shown) => return Some(self.viewing_key(document, shown, key)),
            Zone::Splitter(region) => return Some(self.splitter_key(document, region, key)),
            _ => {}
        }
        match key {
            RasterKey::NextRegion | RasterKey::PreviousRegion => {
                self.next_region(document, matches!(key, RasterKey::NextRegion));
                Some(RasterOutcome::Continue)
            }
            RasterKey::NextZone | RasterKey::PreviousZone => {
                let forward = matches!(key, RasterKey::NextZone);
                self.region_tab(document, forward)
                    .then_some(RasterOutcome::Continue)
            }
            RasterKey::Previous | RasterKey::Next if self.zone == Zone::Choices => {
                let forward = matches!(key, RasterKey::Next);
                self.step_choice(document, forward)
                    .then_some(RasterOutcome::Continue)
            }
            _ => None,
        }
    }
}
