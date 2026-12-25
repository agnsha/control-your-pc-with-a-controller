//! The quick menu: what is in it, where the person is in it, and what they
//! choose most.

use brain::{Does, GROUPS, Preferences, Shortcut};
use model::MenuStep;
use screen::{MENU_ROWS, MenuItem, MenuView};
use std::collections::BTreeMap;

/// Things in the first group, at most.
const OFTEN: usize = 2 * MENU_ROWS;
/// Things whose use is counted, at most. A file that is larger is not ours.
const COUNTED: usize = 500;

/// How often each thing was chosen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counts(BTreeMap<String, u32>);

impl Counts {
    /// Reads lines of a number and a name. What makes no sense is skipped.
    pub fn from_text(text: &str) -> Self {
        let lines = text.lines().filter_map(|line| {
            let (times, name) = line.split_once(' ')?;
            Some((name.to_owned(), times.parse().ok()?))
        });
        Self(lines.take(COUNTED).collect())
    }

    pub fn to_text(&self) -> String {
        self.0.iter().map(|(name, times)| format!("{times} {name}\r\n")).collect()
    }

    fn of(&self, item: &MenuItem) -> u32 {
        key(item).and_then(|key| self.0.get(&key)).copied().unwrap_or(0)
    }

    fn count(&mut self, item: &MenuItem) {
        if let Some(key) = key(item)
            && (self.0.len() < COUNTED || self.0.contains_key(&key))
        {
            let times = self.0.entry(key).or_default();
            *times = times.saturating_add(1);
        }
    }
}

/// Windows are not counted: their titles change all the time.
fn key(item: &MenuItem) -> Option<String> {
    match item {
        MenuItem::Window(..) => None,
        MenuItem::Program(name) => Some(format!("program {name}")),
        MenuItem::Action(does) => Some(format!("action {}", does.name())),
    }
}

#[derive(Debug, Default)]
pub struct Menu {
    open: bool,
    groups: Vec<(&'static str, Vec<MenuItem>)>,
    group: usize,
    at: usize,
    /// What was chosen, until the desktop side has done it.
    pub used: Counts,
}

impl Menu {
    /// Closed, knowing what was chosen before.
    pub fn knowing(used: Counts) -> Self {
        Self { used, ..Self::default() }
    }

    /// Begins anew with what there is now.
    pub fn open(&mut self, windows: Vec<(String, usize)>, programs: &[String], wishes: &Preferences) {
        let windows: Vec<MenuItem> = windows.into_iter().map(|(t, w)| MenuItem::Window(t, w)).collect();
        let programs: Vec<MenuItem> = programs.iter().cloned().map(MenuItem::Program).collect();
        let actions = GROUPS.map(|(name, all)| {
            let fit = all.iter().copied().filter(|does| belongs(*does, wishes));
            (name, fit.map(MenuItem::Action).collect::<Vec<_>>())
        });
        let mut groups = vec![("Open windows", windows), ("Programs", programs)];
        groups.extend(actions.into_iter().filter(|(_, all)| !all.is_empty()));
        // What this person uses most, from everywhere, comes first of all.
        let mut often: Vec<MenuItem> =
            groups.iter().flat_map(|(_, all)| all).filter(|item| self.used.of(item) > 0).cloned().collect();
        for (_, all) in &mut groups {
            // Those never used keep their order.
            all.sort_by_key(|item| std::cmp::Reverse(self.used.of(item)));
        }
        often.sort_by_key(|item| std::cmp::Reverse(self.used.of(item)));
        often.truncate(OFTEN);
        if !often.is_empty() {
            groups.insert(0, ("Counts most", often));
        }
        (self.groups, self.group, self.at, self.open) = (groups, 0, 0, true);
    }

    /// Follows one step. Returns what was chosen.
    pub fn step(&mut self, chore: MenuStep) -> Option<MenuItem> {
        if !self.open {
            return None;
        }
        let items = self.groups.get(self.group).map_or(0, |g| g.1.len());
        let groups = self.groups.len().max(1);
        let last = items.saturating_sub(1);
        match chore {
            // Round and round, so that the end is one step from the start.
            MenuStep::Up if self.at < 2 => self.at = (self.at + (last - self.at.min(last)) / 2 * 2).min(last),
            MenuStep::Up => self.at -= 2,
            MenuStep::Down if self.at / 2 == last / 2 => self.at %= 2,
            MenuStep::Down => self.at = (self.at + 2).min(last),
            MenuStep::Left => self.at = self.at.saturating_sub(1),
            MenuStep::Right => self.at = (self.at + 1).min(last),
            MenuStep::GroupBefore => (self.group, self.at) = ((self.group + groups - 1) % groups, 0),
            MenuStep::GroupAfter => (self.group, self.at) = ((self.group + 1) % groups, 0),
            MenuStep::Choose => {
                let chosen = self.groups.get(self.group).and_then(|g| g.1.get(self.at)).cloned();
                if let Some(item) = &chosen {
                    self.used.count(item);
                }
                return chosen;
            }
            MenuStep::Close => self.open = false,
            MenuStep::Open => {}
        }
        None
    }

    /// What should be on the screen.
    pub fn view(&self) -> Option<MenuView> {
        if !self.open {
            return None;
        }
        let name = |i: usize| self.groups.get(i % self.groups.len().max(1)).map_or("", |g| g.0);
        let all = self.groups.get(self.group).map_or(&[][..], |g| &g.1);
        // The row of the chosen one stays in sight, a page at a time would
        // make the eyes search.
        let first = (self.at / 2).saturating_sub(MENU_ROWS - 1) * 2;
        Some(MenuView {
            groups: [
                name(self.group + self.groups.len().saturating_sub(1)),
                name(self.group),
                name(self.group + 1),
            ],
            items: all.iter().skip(first).take(2 * MENU_ROWS).cloned().collect(),
            chosen: self.at - first,
            place: (if all.is_empty() { 0 } else { self.at + 1 }, all.len()),
        })
    }
}

/// Is it something to choose from a menu?
fn belongs(does: Does, wishes: &Preferences) -> bool {
    let own = GROUPS.iter().find(|g| g.0 == "Yours").and_then(|g| g.1.iter().position(|d| *d == does));
    if let Some(which) = own {
        return wishes.shortcuts.get(which).is_some_and(|s| *s != Shortcut::Unset);
    }
    // These need a button that is held, or are the menu itself.
    !matches!(does, Does::Nothing | Does::QuickMenu | Does::SlowPointer)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu(used: Counts) -> Menu {
        let mut menu = Menu { used, ..Menu::default() };
        let windows = vec![("Notes".to_owned(), 7), ("Mail".to_owned(), 8)];
        let programs = ["Calculator".to_owned(), "Paint".to_owned(), "Word".to_owned()];
        menu.open(windows, &programs, &Preferences::default());
        menu
    }

    fn names(menu: &Menu) -> Vec<String> {
        menu.view().unwrap().items.iter().map(|i| i.name().to_owned()).collect()
    }

    #[test]
    fn what_is_used_most_comes_first_and_is_kept() {
        let mut used = Counts::default();
        (0..3).for_each(|_| used.count(&MenuItem::Program("Word".into())));
        used.count(&MenuItem::Action(Does::Paste));
        let used = Counts::from_text(&used.to_text());
        let mut menu = menu(used);
        assert_eq!(menu.view().unwrap().groups[1], "Counts most");
        assert_eq!(names(&menu), ["Word", "Paste"]);
        menu.step(MenuStep::GroupAfter);
        assert_eq!(names(&menu), ["Notes", "Mail"], "windows stay as Windows has them");
        menu.step(MenuStep::GroupAfter);
        assert_eq!(names(&menu), ["Word", "Calculator", "Paint"]);
    }

    #[test]
    fn steps_stay_inside_and_choosing_counts() {
        let mut menu = menu(Counts::default());
        menu.step(MenuStep::GroupAfter);
        for step in [MenuStep::Down, MenuStep::Right, MenuStep::Down, MenuStep::Down] {
            menu.step(step);
            assert!(menu.view().unwrap().chosen < 3, "{step:?}");
        }
        menu.step(MenuStep::Up);
        menu.step(MenuStep::Up);
        let chosen = menu.step(MenuStep::Choose).unwrap();
        assert!(matches!(chosen, MenuItem::Program(_)));
        assert!(menu.used.of(&chosen) == 1);
        menu.step(MenuStep::Close);
        assert!(menu.view().is_none() && menu.step(MenuStep::Choose).is_none());
    }

    #[test]
    fn every_action_can_be_reached_but_the_ones_that_make_no_sense() {
        let mut menu = menu(Counts::default());
        let mut seen = Vec::new();
        for _ in 0..menu.groups.len() {
            let items = &menu.groups[menu.group].1;
            seen.extend(items.iter().filter_map(|i| match i {
                MenuItem::Action(does) => Some(*does),
                MenuItem::Window(..) | MenuItem::Program(_) => None,
            }));
            menu.step(MenuStep::GroupAfter);
        }
        let unfit = Does::ALL.into_iter().filter(|d| !belongs(*d, &Preferences::default()));
        assert_eq!(seen.len() + unfit.count(), Does::ALL.len());
        assert!(seen.contains(&Does::DragLock) && !seen.contains(&Does::Shortcut1));
    }

    #[test]
    fn a_long_group_keeps_the_chosen_row_in_sight() {
        let mut menu = Menu::default();
        let programs: Vec<String> = (0..61).map(|i| format!("P{i:02}")).collect();
        menu.open(Vec::new(), &programs, &Preferences::default());
        menu.step(MenuStep::GroupAfter);
        for _ in 0..40 {
            menu.step(MenuStep::Down);
            let view = menu.view().unwrap();
            assert_eq!(view.items[view.chosen].name(), format!("P{:02}", view.place.0 - 1));
        }
        menu.step(MenuStep::GroupBefore);
        menu.step(MenuStep::GroupAfter);
        menu.step(MenuStep::Up);
        assert_eq!(menu.view().unwrap().place, (61, 61), "up from the top is the end");
    }
}
