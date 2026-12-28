//! Sprites that change only their depth are drawn in their new place.
//!
//! Bevy 0.20 keeps the queue of what it draws from one frame to the next,
//! each sprite with the depth it had when it was queued, and queues a sprite
//! again only when its picture changes. The painter's order of this game
//! changes the depths of still sprites as others move, come or go: a castle
//! would keep an old depth and cover its own waving banners, queued again at
//! each of their pictures.
use bevy::{
    ecs::entity::EntityHashMap,
    prelude::*,
    sprite_render::{
        EntitiesNeedingSpecialization, SpriteMeshMaterial, check_entities_needing_specialization,
    },
};

pub fn plugin(app: &mut App) {
    app.add_systems(
        PostUpdate,
        requeue
            .after(TransformSystems::Propagate)
            .after(check_entities_needing_specialization::<SpriteMeshMaterial>),
    );
}
/// Queues again the sprites whose depth is not that of the last frame.
fn requeue(
    moved: Query<(Entity, &GlobalTransform), (With<Sprite>, Changed<GlobalTransform>)>,
    mut gone: RemovedComponents<Sprite>,
    mut depths: Local<EntityHashMap<f32>>,
    mut queue: ResMut<EntitiesNeedingSpecialization<SpriteMeshMaterial>>,
) {
    for e in gone.read() {
        depths.remove(&e);
    }
    for (e, at) in &moved {
        let z = at.translation().z;
        if depths.insert(e, z).is_some_and(|old| old != z) {
            queue.changed.push(e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sprite_with_a_new_depth_is_queued_again() {
        let mut app = App::new();
        app.init_resource::<EntitiesNeedingSpecialization<SpriteMeshMaterial>>()
            .add_systems(Update, requeue);
        let e = (app.world_mut())
            .spawn((Sprite::default(), GlobalTransform::from_xyz(1., 2., 3.)))
            .id();
        let mut step = |at: Option<GlobalTransform>| {
            if let Some(at) = at {
                *app.world_mut().get_mut::<GlobalTransform>(e).unwrap() = at;
            }
            app.update();
            let mut queue = (app.world_mut())
                .resource_mut::<EntitiesNeedingSpecialization<SpriteMeshMaterial>>();
            std::mem::take(&mut queue.changed)
        };
        assert!(
            step(None).is_empty(),
            "a new sprite is queued by the engine"
        );
        // Moving on the map keeps its place in the queue.
        assert!(step(Some(GlobalTransform::from_xyz(5., 2., 3.))).is_empty());
        assert_eq!(step(Some(GlobalTransform::from_xyz(5., 2., 2.5))), [e]);
        assert!(step(None).is_empty());
    }
}
