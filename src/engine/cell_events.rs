use bevy::{
    asset::Assets,
    color::Color,
    ecs::{
        entity::Entity,
        event::EntityEvent,
        observer::On,
        system::{Commands, Query, Res, ResMut},
    },
    pbr::{MeshMaterial3d, StandardMaterial},
    shape::Sphere,
    transform::components::Transform,
};

use bevy_mesh::{Mesh, Mesh3d};
use bevy_picking::events::{PointerOut, PointerOver};
use cgmath::Point3;

use crate::{
    engine::{
        selection::{self, Selected},
        state::{ApplicationState, Level, PlantState, RunningState, SimulationTime},
    },
    model::{
        cell::Cell,
        hormone::{CellHormoneFlow, Phytohormones},
        organ::{Organ, OrganType},
        tissue::{Tissue, TissueType},
    },
    shared::{cell::CellInformation, math::volume_from_radius},
};

#[derive(EntityEvent)]
pub struct CellDivision {
    pub entity: Entity,
}

#[derive(EntityEvent)]
pub struct CellDifferentiation {
    pub entity: Entity,
}

#[derive(EntityEvent)]
pub struct TissueSpawnsCell {
    pub position: Point3<f32>,
    pub radius: f32,
    pub entity: Entity,
    pub hormones: Phytohormones,
}

#[derive(EntityEvent)]
pub struct CellSpawned {
    pub entity: Entity,
    pub tissue: Entity,
}

pub fn handle_tissue_spawns_cell_event(
    tissue_spawns_cell: On<TissueSpawnsCell>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut tissue_query: Query<(&mut Tissue, &Selected)>,
    organ_query: Query<(&Organ, &Selected)>,
    app_state: Res<ApplicationState>,
    plant_state: Res<PlantState>,
    sim_time: Res<SimulationTime>,
) {
    // Set up the materials.
    let white_matl = materials.add(Color::WHITE);
    let hover_matl = materials.add(Color::from(bevy::color::palettes::tailwind::CYAN_300));
    let selected_matl = materials.add(Color::from(bevy::color::palettes::tailwind::YELLOW_300));

    match &*app_state {
        ApplicationState::Running(app_state) => {
            let tissue_spawns_cell = tissue_spawns_cell.event();
            let (mut tissue, tissue_selected) =
                tissue_query.get_mut(tissue_spawns_cell.entity).unwrap();
            let (organ, _) = organ_query.get(tissue.organ_ref).unwrap();
            let material = if tissue_selected.0 && app_state.level == Level::Tissues {
                selected_matl.clone()
            } else {
                white_matl.clone()
            };
            let cell_entity = commands
                .spawn((
                    Mesh3d(meshes.add(Sphere::new(1.))),
                    MeshMaterial3d(material),
                    Transform::from_xyz(
                        tissue_spawns_cell.position.x,
                        tissue_spawns_cell.position.y,
                        tissue_spawns_cell.position.z,
                    ),
                    Cell::new(
                        volume_from_radius(tissue_spawns_cell.radius),
                        tissue_spawns_cell.entity,
                        sim_time.elapsed,
                        tissue_spawns_cell.hormones,
                        plant_state
                            .tissue_config(&organ.kind, &tissue.kind)
                            .unwrap()
                            .clone(),
                    ),
                    CellInformation::<f32> {
                        position: tissue_spawns_cell.position,
                        radius: tissue_spawns_cell.radius,
                    },
                    Selected(false),
                ))
                .observe(selection::update_material_on::<PointerOver>(
                    hover_matl.clone(),
                    hover_matl.clone(),
                ))
                .observe(selection::update_material_on::<PointerOut>(
                    selected_matl.clone(),
                    white_matl.clone(),
                ))
                .observe(selection::selection_on_mouse_released)
                .id();
            tissue.cell_refs.push(cell_entity);
            commands.trigger(CellSpawned {
                entity: cell_entity,
                tissue: tissue_spawns_cell.entity,
            });
        }
    }
}

pub fn handle_cell_division_events(
    cell_division: On<CellDivision>,
    mut cell_query: Query<(&mut Cell, &mut CellInformation<f32>, &Selected)>,
    tissue_query: Query<&Tissue>,
    sim_time: Res<SimulationTime>,
    mut commands: Commands,
) {
    let event = cell_division.event();
    if let Ok((mut parent_cell, mut cell_info, _)) = cell_query.get_mut(event.entity) {
        // reduce volume of parent cell
        let new_radius = cell_info.radius / 2.;
        let new_volume = volume_from_radius(new_radius);
        parent_cell.on_divide(new_volume, sim_time.elapsed);
        cell_info.radius = new_radius;

        let auxin_flux = parent_cell.auxin_level() / 2.;
        let cytokinin_flux = parent_cell.cytokinin_level() / 2.;
        parent_cell.add_to_hormone_level(Phytohormones {
            auxin_level: -auxin_flux,
            cytokinin_level: -cytokinin_flux,
        });

        let tissue = tissue_query.get(parent_cell.tissue()).unwrap();
        match &tissue.kind {
            TissueType::Meristem => {
                if let Some(config) = &tissue.config.growing_config {
                    let mut position = cell_info.position;
                    position.x += config.growing_direction.x;
                    position.y += config.growing_direction.y;
                    position.z += config.growing_direction.z;

                    // Spawn child cell
                    commands.trigger(TissueSpawnsCell {
                        position,
                        radius: new_radius,
                        entity: parent_cell.tissue(),
                        hormones: Phytohormones {
                            auxin_level: auxin_flux,
                            cytokinin_level: cytokinin_flux,
                        },
                    });
                } else {
                    println!("Cannot find growing config for meristem!");
                }
            }
            TissueType::Parenchyma => {
                println!("Tried to divide a cell in the parenchyma!");
            }
        }
    }
}

pub fn handle_cell_differentiation_events(
    cell_differentiation: On<CellDifferentiation>,
    mut cell_query: Query<(
        &mut Cell,
        &mut CellInformation<f32>,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
    mut tissue_query: Query<(Entity, &mut Tissue, &Selected)>,
    organ_query: Query<&Organ>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
    app_state: Res<ApplicationState>,
    plant_state: Res<PlantState>,
) {
    let white_matl = materials.add(Color::WHITE);
    let selected_matl = materials.add(Color::from(bevy::color::palettes::tailwind::YELLOW_300));
    let entity = cell_differentiation.event().entity;
    if let Ok((mut cell, _, mut cell_material)) = cell_query.get_mut(entity) {
        if let Ok((_, mut old_tissue, _)) = tissue_query.get_mut(cell.tissue()) {
            let organ_ref = old_tissue.organ_ref.clone();
            match old_tissue.kind {
                TissueType::Meristem => {
                    // remove from old tissue
                    let index = old_tissue.cell_refs.iter().position(|c| *c == entity);
                    if let Some(index) = index {
                        old_tissue.cell_refs.remove(index);
                    } else {
                        panic!(
                            "Cell {:?} not found in tissue {:?} with cell refs {:?}",
                            entity,
                            cell.tissue(),
                            old_tissue.cell_refs
                        );
                    }

                    if let Some((new_tissue_entity, mut new_tissue, new_tissue_selected)) =
                        tissue_query
                            .iter_mut()
                            .find(|(_, tissue, _)| tissue.kind == TissueType::Parenchyma)
                    {
                        // add to new tissue
                        new_tissue.cell_refs.push(entity);
                        cell.update_tissue(new_tissue_entity);
                        let organ = organ_query
                            .get(organ_ref)
                            .expect(format!("Can not find organ with id {:?}", organ_ref).as_str());
                        cell.update_tissue_config(
                            plant_state
                                .tissue_config(&organ.kind, &new_tissue.kind)
                                .unwrap()
                                .clone(),
                        );
                        match &*app_state {
                            ApplicationState::Running(RunningState {
                                level: Level::Tissues,
                                ..
                            }) => {
                                let material = if new_tissue_selected.0 {
                                    selected_matl.clone()
                                } else {
                                    white_matl.clone()
                                };
                                cell_material.0 = material;
                            }
                            _ => {}
                        };
                    } else {
                        let mut new_tissue = Tissue::new(
                            TissueType::Parenchyma,
                            plant_state
                                .tissue_config(&OrganType::Stem, &TissueType::Parenchyma)
                                .unwrap()
                                .clone(),
                            organ_ref,
                        );
                        new_tissue.cell_refs.push(entity);
                        let tissue_entity = commands.spawn((new_tissue, Selected(false)));
                        cell.update_tissue(tissue_entity.id());
                        cell_material.0 = white_matl.clone();
                    }
                }
                _ => {
                    println!("Only meristem cells can differentiate")
                }
            }
        } else {
            println!("Cannot find tissue with id {:?}", cell.tissue());
        }
    } else {
        println!("Cannot find cell with id {:?}", entity);
    }
}

pub fn handle_hormone_flow_events(
    on_hormone_flow: On<CellHormoneFlow>,
    mut cell_query: Query<&mut Cell>,
) {
    let event = on_hormone_flow.event();
    let mut cell = cell_query.get_mut(event.entity).expect(
        format!(
            "Can not find target cell of hormone flow: {:?}",
            event.entity
        )
        .as_str(),
    );
    cell.add_to_hormone_level(event.amount);
}
