// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! Where each filed file goes: photos to the Amazon upload, and videos, Live Photo videos,
//! sidecars, and Motion Photo copies to the targets in order while each has room.

use std::collections::HashMap;

use chrono::NaiveDateTime;

use crate::engine::config::{LiveVideo, Routing, Target, TargetKind};
use crate::engine::model::{AssetKind, Role};

/// What a file is for routing; the order is the order in which targets are filled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    Video,
    LiveVideo,
    Sidecar,
    MotionCopy,
}

#[derive(Debug, Clone)]
pub struct Routable {
    pub file_id: i64,
    pub kind: AssetKind,
    pub role: Role,
    pub size: u64,
    pub capture: NaiveDateTime,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Routes {
    /// Files staged for the browser upload to Amazon Photos.
    pub amazon: Vec<i64>,
    /// Files assigned to each target, by target name.
    pub targets: HashMap<String, Vec<i64>>,
    /// Files no destination has room for.
    pub local_only: Vec<i64>,
}

pub fn route(
    files: &[Routable],
    targets: &[Target],
    used: &HashMap<String, u64>,
    routing: &Routing,
) -> Routes {
    let mut routes = assign(files, targets, used, routing);
    let photos: Vec<i64> = files
        .iter()
        .filter(|file| stages_with_photos(file, routing))
        .map(|file| file.file_id)
        .collect();
    routes.amazon.splice(0..0, photos);
    routes
}

/// Assigns the files that go to targets, and only those, to the first target with room.
pub fn assign(
    files: &[Routable],
    targets: &[Target],
    used: &HashMap<String, u64>,
    routing: &Routing,
) -> Routes {
    let mut routes = Routes::default();
    let mut pending: Vec<(Class, &Routable)> = files
        .iter()
        .filter_map(|file| target_class(file, routing).map(|class| (class, file)))
        .collect();
    pending.sort_by_key(|(class, file)| (*class, file.capture, file.file_id));
    let mut room: Vec<u64> = targets
        .iter()
        .map(|t| {
            t.budget_bytes()
                .saturating_sub(used.get(&t.name).copied().unwrap_or(0))
        })
        .collect();
    for (class, file) in pending {
        let chosen = targets.iter().zip(room.iter_mut()).find(|(target, room)| {
            accepts(target, class)
                && file.size <= **room
                && target.max_file_bytes().is_none_or(|max| file.size <= max)
        });
        match chosen {
            Some((target, room)) => {
                *room -= file.size;
                if target.kind == TargetKind::Amazon {
                    routes.amazon.push(file.file_id);
                }
                routes
                    .targets
                    .entry(target.name.clone())
                    .or_default()
                    .push(file.file_id);
            }
            None => routes.local_only.push(file.file_id),
        }
    }
    routes
}

fn stages_with_photos(file: &Routable, routing: &Routing) -> bool {
    match file.role {
        Role::Sidecar => false,
        Role::LiveVideo => routing.live_video == LiveVideo::Amazon,
        _ => file.kind != AssetKind::Video,
    }
}

fn target_class(file: &Routable, routing: &Routing) -> Option<Class> {
    match (file.kind, file.role) {
        (_, Role::Sidecar) => Some(Class::Sidecar),
        (_, Role::LiveVideo) if routing.live_video == LiveVideo::Targets => Some(Class::LiveVideo),
        (AssetKind::Video, _) => Some(Class::Video),
        (AssetKind::Motion, Role::Primary) if routing.motion_photo_copy => Some(Class::MotionCopy),
        _ => None,
    }
}

/// An Amazon target takes only videos, which Amazon Photos counts against its video allowance.
fn accepts(target: &Target, class: Class) -> bool {
    target.kind == TargetKind::Rclone || class == Class::Video
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(day: u32) -> NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2024, 1, day)
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap()
    }

    fn file(file_id: i64, kind: AssetKind, role: Role, size: u64, day: u32) -> Routable {
        Routable {
            file_id,
            kind,
            role,
            size,
            capture: at(day),
        }
    }

    fn target(name: &str, kind: TargetKind, budget: &str, max_file: Option<&str>) -> Target {
        Target {
            name: name.into(),
            kind,
            remote: (kind == TargetKind::Rclone).then(|| format!("{name}:x")),
            budget: budget.into(),
            max_file: max_file.map(Into::into),
        }
    }

    #[test]
    fn photos_stage_for_amazon_and_the_rest_fill_targets_in_order() {
        let files = [
            file(1, AssetKind::Photo, Role::Primary, 5, 1),
            file(2, AssetKind::Photo, Role::Edit, 5, 1),
            file(3, AssetKind::Video, Role::Primary, 60, 3),
            file(4, AssetKind::Video, Role::Primary, 50, 2),
            file(5, AssetKind::Live, Role::Primary, 5, 1),
            file(6, AssetKind::Live, Role::LiveVideo, 3, 1),
            file(7, AssetKind::Photo, Role::Sidecar, 1, 1),
            file(8, AssetKind::Motion, Role::Primary, 8, 1),
            file(9, AssetKind::Video, Role::Primary, 500, 4),
        ];
        let targets = [
            target("amazon", TargetKind::Amazon, "100", Some("55")),
            target("drive", TargetKind::Rclone, "90", None),
        ];
        let used = HashMap::from([("drive".to_owned(), 10)]);
        let routes = route(&files, &targets, &used, &Routing::default());
        assert_eq!(routes.amazon, [1, 2, 5, 8, 4]);
        assert_eq!(routes.targets["amazon"], [4]);
        assert_eq!(routes.targets["drive"], [3, 6, 7, 8]);
        assert_eq!(routes.local_only, [9]);
    }

    #[test]
    fn live_videos_stage_with_their_photos_when_routing_says_so() {
        let files = [file(1, AssetKind::Live, Role::LiveVideo, 3, 1)];
        let routing = Routing {
            live_video: LiveVideo::Amazon,
            motion_photo_copy: false,
        };
        let routes = route(&files, &[], &HashMap::new(), &routing);
        assert_eq!(
            routes,
            Routes {
                amazon: vec![1],
                ..Routes::default()
            }
        );
    }
}
