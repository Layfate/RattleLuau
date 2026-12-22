//! Rocks that players click until they break.

use roblox::*;
use shared::Gem;

const RESPAWN: f64 = 5.0;

fn color(gem: Gem) -> Color3 {
    match gem {
        Gem::Quartz => Color3::from_rgb(235, 230, 245),
        Gem::Ruby => Color3::from_rgb(200, 30, 60),
        Gem::Diamond => Color3::from_rgb(110, 220, 255),
    }
}

/// Puts a rock in the world, and another a while after it breaks. `mine` gets
/// each player who clicks, and gives how much of the rock they mine. `found`
/// gets whoever breaks it.
pub fn spawn<M, F>(position: Vector3, random: Random, mine: M, found: F)
where
    M: Fn(&Player) -> i32 + Clone + 'static,
    F: Fn(&Player, Gem) + Clone + 'static,
{
    let gem = Gem::from_roll(random.next_number());
    let rock = Part::new();
    rock.set_name(&format!("{gem:?}"));
    rock.set_size(Vector3::one() * 4.0);
    rock.set_position(position);
    rock.set_color(color(gem));
    rock.set_material(Enum::Material::Glass);
    rock.set_anchored(true);

    let click = ClickDetector::new();
    click.set_max_activation_distance(16.0);
    click.set_parent(&rock);

    let mut left = gem.hardness();
    click.mouse_click().connect(move |player| {
        let power = mine(&player);
        if left <= 0 || power <= 0 {
            return;
        }
        left -= power;
        if left > 0 {
            // It shrinks as it's mined.
            rock.set_size(Vector3::one() * (2.0 + 2.0 * left as f64 / gem.hardness() as f64));
            return;
        }
        rock.destroy();
        found(&player, gem);
        let (mine, found) = (mine.clone(), found.clone());
        task::delay(RESPAWN, move || spawn(position, random, mine, found));
    });
    rock.set_parent(&workspace());
}
