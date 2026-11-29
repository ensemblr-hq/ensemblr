//! The one entity of a type the app keeps in a global, for views that read
//! it with or without anything having built it first.

use gpui::{App, AppContext as _, Entity, Global};

/// The entity of `T` the app keeps.
struct Shared<T: 'static>(Entity<T>);

impl<T: 'static> Global for Shared<T> {}

/// The app's one `T`, built with `build` the first time it is asked for.
pub(crate) fn of<T: 'static>(cx: &mut App, build: impl FnOnce() -> T) -> Entity<T> {
    if let Some(Shared(entity)) = cx.try_global::<Shared<T>>() {
        return entity.clone();
    }
    let entity = cx.new(|_| build());
    cx.set_global(Shared(entity.clone()));
    entity
}

/// The app's one `T`, if anything built it.
pub(crate) fn get<T: 'static>(cx: &App) -> Option<Entity<T>> {
    cx.try_global::<Shared<T>>()
        .map(|Shared(entity)| entity.clone())
}
