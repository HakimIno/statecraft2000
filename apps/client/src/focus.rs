//! Where the camera looks, and from how far.
use crate::{
    camera::{self, Camera},
    menu::Menu,
    scene, terrain,
};
use game_core::grid::Cell;

pub const HOME_HALF_HEIGHT: f32 = 28.0;

/// Opening view of a played town.
pub const TOWN_HALF_HEIGHT: f32 = 135.0;

/// The land around a place where there may be a town.
pub const LAND_HALF_HEIGHT: f32 = 620.0;

pub fn focus_point(cell: Cell) -> camera::Vec3 {
    let (x, z) = cell.origin().centimetres();
    let half = game_core::grid::CELL_METRES as f32 / 2.0;
    terrain::point(x as f32 / 100.0 + half, z as f32 / 100.0 + half)
}

/// The land that the camera looks at.
pub fn focus_cell(camera: &Camera) -> Cell {
    let [x, _, z] = camera.focus();
    let edge = game_core::grid::WORLD_METRES as f32 - 1.0;
    scene::cell_at(x.clamp(0.0, edge), z.clamp(0.0, edge)).expect("on the map")
}

/// Where the start screen looks, and from how far.
pub fn menu_view(menu: &Menu) -> (camera::Vec3, f32) {
    let nation = menu.chosen();
    let founded = menu.opening().town_centre(nation).is_some();
    let half_height = if founded {
        TOWN_HALF_HEIGHT
    } else {
        LAND_HALF_HEIGHT
    };
    (focus_point(menu.town(nation)), half_height)
}
