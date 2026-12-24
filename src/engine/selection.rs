use std::fmt::Debug;

use bevy::{
    asset::{Assets, Handle},
    color::{
        palettes::{css::WHITE, tailwind::YELLOW_300},
        Color,
    },
    ecs::{
        component::Component,
        entity::Entity,
        event::EntityEvent,
        observer::On,
        query::{With, Without},
        system::{Commands, Query, Res, ResMut},
    },
    pbr::{MeshMaterial3d, StandardMaterial},
};
use bevy_picking::events::PointerRelease;

use crate::{
    engine::state::{ApplicationStateChanged, RunningState},
    model::{cell::Cell, tissue::Tissue},
};

use super::state::{ApplicationState, Level};

#[derive(Component)]
pub struct Selected(pub bool);

#[derive(EntityEvent)]
pub struct SelectCell {
    pub entity: Entity,
}
#[derive(EntityEvent)]
pub struct SelectTissue {
    pub entity: Entity,
}

/// Returns an observer that updates the entity's material to the one specified.
pub fn selection_on_mouse_released(
    click: On<PointerRelease>,
    state: Res<ApplicationState>,
    mut cell_query: Query<&Cell>,
    mut commands: Commands,
) {
    match &*state {
        ApplicationState::Running(RunningState {
            level: Level::Cells,
            ..
        }) => {
            commands.trigger(SelectCell {
                entity: click.event_target(),
            });
        }
        ApplicationState::Running(RunningState {
            level: Level::Tissues,
            ..
        }) => {
            let bio_cell = cell_query.get_mut(click.event_target()).unwrap();
            commands.trigger(SelectTissue {
                entity: bio_cell.tissue(),
            });
        }
    }
}

pub fn handle_select_cell_event(
    on_select_cell: On<SelectCell>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cell_query: Query<(&mut MeshMaterial3d<StandardMaterial>, &mut Selected)>,
    app_state: Res<ApplicationState>,
) {
    let selected_matl = materials.add(Color::from(YELLOW_300));
    let default_matl = materials.add(Color::from(WHITE));
    let cell = on_select_cell.event().entity;
    let (mut material, mut cell_selected) = cell_query.get_mut(cell).unwrap();
    cell_selected.0 = !cell_selected.0;
    match &*app_state {
        ApplicationState::Running(RunningState {
            level: Level::Cells,
            ..
        }) => {
            if cell_selected.0 {
                material.0 = selected_matl.clone();
            } else {
                material.0 = default_matl.clone();
            }
        }
        _ => {}
    }
}

pub fn handle_select_tissue_event(
    on_select_tissue: On<SelectTissue>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cell_query: Query<&mut MeshMaterial3d<StandardMaterial>, With<Cell>>,
    mut tissue_query: Query<(&Tissue, &mut Selected), Without<Cell>>,
    app_state: Res<ApplicationState>,
) {
    let selected_matl = materials.add(Color::from(YELLOW_300));
    let default_matl = materials.add(Color::from(WHITE));
    let select_tissue = on_select_tissue.event();
    let (tissue, mut tissue_selected) = tissue_query.get_mut(select_tissue.entity).unwrap();
    tissue_selected.0 = !tissue_selected.0;
    match &*app_state {
        ApplicationState::Running(RunningState {
            level: Level::Tissues,
            ..
        }) => {
            for cell_entity in tissue.cell_refs.clone() {
                let mut cell_material = cell_query.get_mut(cell_entity).unwrap();
                if tissue_selected.0 {
                    cell_material.0 = selected_matl.clone();
                } else {
                    cell_material.0 = default_matl.clone();
                }
            }
        }
        _ => {}
    }
}

pub fn handle_application_state_changed_event(
    _on_change: On<ApplicationStateChanged>, // run only on change
    mut materials: ResMut<Assets<StandardMaterial>>,
    cell_query: Query<(&mut MeshMaterial3d<StandardMaterial>, &Selected, &Cell)>,
    tissue_query: Query<&Selected, With<Tissue>>,
    app_state: Res<ApplicationState>,
) {
    let selected_matl = materials.add(Color::from(YELLOW_300));
    let default_matl = materials.add(Color::from(WHITE));
    match &*app_state {
        ApplicationState::Running(RunningState {
            level: Level::Cells,
            ..
        }) => {
            for (mut material, selected, _) in cell_query {
                if selected.0 {
                    material.0 = selected_matl.clone();
                } else {
                    material.0 = default_matl.clone();
                }
            }
        }
        ApplicationState::Running(RunningState {
            level: Level::Tissues,
            ..
        }) => {
            for (mut material, _, cell) in cell_query {
                if let Ok(selected) = tissue_query.get(cell.tissue()) {
                    if selected.0 {
                        material.0 = selected_matl.clone();
                    } else {
                        material.0 = default_matl.clone();
                    }
                }
            }
        }
    }
}

/// Returns an observer that updates the entity's material to the one specified.
pub fn update_material_on<E: EntityEvent + Debug>(
    on_selected_material: Handle<StandardMaterial>,
    on_not_selected_material: Handle<StandardMaterial>,
) -> impl Fn(
    On<E>,
    Query<(&mut MeshMaterial3d<StandardMaterial>, &Selected, &Cell)>,
    Query<&Selected, With<Tissue>>,
    Res<ApplicationState>,
) {
    // An observer closure that captures `new_material`. We do this to avoid needing to write four
    // versions of this observer, each triggered by a different event and with a different hardcoded
    // material. Instead, the event type is a generic, and the material is passed in.
    move |trigger, mut cell_query, tissue_query, app_state| {
        if let Ok((mut material, cell_selected, cell)) = cell_query.get_mut(trigger.event_target())
        {
            let selected;
            match &*app_state {
                ApplicationState::Running(RunningState {
                    level: Level::Cells,
                    ..
                }) => {
                    selected = cell_selected.0;
                }
                ApplicationState::Running(RunningState {
                    level: Level::Tissues,
                    ..
                }) => {
                    selected = tissue_query.get(cell.tissue()).unwrap().0;
                }
            }
            if selected {
                material.0 = on_selected_material.clone();
            } else {
                material.0 = on_not_selected_material.clone();
            }
        }
    }
}
