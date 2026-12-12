//! Zombies and the Special Zombies, how they find their way, and whom they go after.

pub mod hellhound;
pub mod hellhound_rig;
pub mod nav;
pub mod nova;
pub mod request;
pub mod sapper;
pub mod special;
pub mod target;
pub mod zombie;

/// Tests of a deferred command on an enemy despawned before it lands (#650, #681).
#[cfg(test)]
pub(crate) mod race {
    use bevy::prelude::*;

    #[derive(Resource)]
    struct Doomed(Entity);

    fn despawn_doomed(mut commands: Commands, doomed: Res<Doomed>) {
        commands.entity(doomed.0).despawn();
    }

    /// Runs `system` in a frame where `doomed` is despawned by a system whose commands land first:
    /// the entity dies between `system` queueing its command and the command landing.
    pub(crate) fn race_a_despawn<M>(world: &mut World, doomed: Entity, system: impl IntoScheduleConfigs<bevy::ecs::system::ScheduleSystem, M>) {
        world.insert_resource(Doomed(doomed));
        let mut schedule = Schedule::default();
        schedule.add_systems((despawn_doomed, system).chain_ignore_deferred());
        schedule.run(world);
        assert!(world.get_entity(doomed).is_err(), "the entity is gone");
    }
}
