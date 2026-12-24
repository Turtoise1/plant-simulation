use bevy_egui::{EguiPlugin, EguiPrimaryContextPass};
use bevy_panorbit_camera::PanOrbitCameraPlugin;
use cgmath::Point3;
use engine::{
    camera::spawn_camera,
    gui,
    selection::{self, Selected},
    simulation,
    state::{handle_tab_to_switch_modes, ApplicationStatePlugin},
};

use bevy::prelude::*;
use model::tissue::{self, Tissue, TissueType};

use crate::{
    engine::{
        cell_events::{self, TissueSpawnsCell},
        state::{self, PlantState},
    },
    model::{
        hormone::Phytohormones,
        organ::{Organ, OrganConfig, OrganType},
    },
};

mod engine;
mod model;
mod shared;

pub fn spawn_light(mut commands: Commands) {
    // light
    commands.spawn((
        DirectionalLight::default(),
        Transform::from_rotation(Quat::from_rotation_x(5.)),
    ));
}

pub fn spawn_cells(mut commands: Commands, plant_state: Res<PlantState>) {
    let stem = Organ::new(OrganType::Stem, OrganConfig::new());
    let stem_entity = commands.spawn((stem, Selected(false))).id();
    let meristem = Tissue::new(
        TissueType::Meristem,
        plant_state
            .tissue_config(&OrganType::Stem, &TissueType::Meristem)
            .unwrap()
            .clone(),
        stem_entity,
    );
    let meristem_entity = commands.spawn((meristem, Selected(false))).id();
    let mut hormones = Phytohormones::new();
    hormones.auxin_level = 0.6;
    commands.trigger(TissueSpawnsCell {
        position: Point3::new(0.5, 0.0, 0.0),
        radius: 0.8,
        entity: meristem_entity,
        hormones: hormones.clone(),
    });
    commands.trigger(TissueSpawnsCell {
        position: Point3::new(-0.5, 0.0, 0.0),
        radius: 1.,
        entity: meristem_entity,
        hormones: hormones.clone(),
    });
    commands.trigger(TissueSpawnsCell {
        position: Point3::new(0.0, 0.0, 0.5),
        radius: 0.75,
        entity: meristem_entity,
        hormones: hormones.clone(),
    });
    commands.trigger(TissueSpawnsCell {
        position: Point3::new(0.0, 0.0, -0.5),
        radius: 1.,
        entity: meristem_entity,
        hormones: hormones.clone(),
    });
}

fn main() {
    App::new()
        .add_plugins((
            DefaultPlugins,
            PanOrbitCameraPlugin,
            MeshPickingPlugin,
            EguiPlugin::default(),
        ))
        .add_plugins(ApplicationStatePlugin)
        .add_systems(
            Startup,
            (
                spawn_camera,
                spawn_light,
                spawn_cells,
                state::setup_config_watcher,
            ),
        )
        .add_systems(
            PreUpdate,
            (simulation::pre_update, state::update_plant_state),
        )
        .add_systems(
            Update,
            (
                simulation::update_simulation_time,
                simulation::update,
                handle_tab_to_switch_modes,
            ),
        )
        .add_systems(PostUpdate, simulation::post_update)
        .add_systems(EguiPrimaryContextPass, gui::show_gui)
        .add_observer(tissue::update_central_cell)
        .add_observer(cell_events::handle_cell_division_events)
        .add_observer(cell_events::handle_cell_differentiation_events)
        .add_observer(cell_events::handle_tissue_spawns_cell_event)
        .add_observer(cell_events::handle_hormone_flow_events)
        .add_observer(selection::handle_select_cell_event)
        .add_observer(selection::handle_select_tissue_event)
        .add_observer(selection::handle_application_state_changed_event)
        .run();
}
