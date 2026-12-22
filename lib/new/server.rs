//! Puts coins in the world and counts who picks them up.

use roblox::*;
use shared::{Message, REMOTE};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

const COUNT: usize = 10;

struct Game {
    remote: RemoteEvent,
    /// Coins by user id.
    coins: HashMap<i64, i64>,
    left: usize,
    started: f64,
}

impl Game {
    fn pick_up(&mut self, player: &Player) {
        let coins = self.coins.entry(player.user_id()).or_insert(0);
        *coins += 1;
        self.remote.fire_client(player, Message::Coins(*coins));
        self.left -= 1;
        if self.left == 0 {
            self.remote.fire_all_clients(Message::AllFound { seconds: clock() - self.started });
        }
    }
}

fn spawn_coin(position: Vector3, game: Rc<RefCell<Game>>) {
    let coin = Part::new();
    coin.set_name("Coin");
    coin.set_shape(Enum::PartType::Cylinder);
    coin.set_size(Vector3::new(0.5, 3.0, 3.0));
    coin.set_position(position);
    coin.set_color(Color3::from_rgb(255, 200, 40));
    coin.set_material(Enum::Material::Neon);
    coin.set_anchored(true);
    coin.set_can_collide(false);
    coin.set_parent(&workspace());

    let mut taken = false;
    coin.touched().connect(move |hit| {
        let Some(character) = hit.parent() else { return };
        let Some(player) = Players::service().get_player_from_character(&character) else { return };
        if taken {
            return;
        }
        taken = true;
        game.borrow_mut().pick_up(&player);
        coin.destroy();
    });
}

fn main() {
    let remote = RemoteEvent::new();
    remote.set_name(REMOTE);
    remote.set_parent(&ReplicatedStorage::service());

    let game = Game { remote, coins: HashMap::new(), left: COUNT, started: clock() };
    let game = Rc::new(RefCell::new(game));
    for i in 0..COUNT {
        spawn_coin(Vector3::new(i as f64 * 6.0 - 27.0, 3.0, 20.0), game.clone());
    }
    println!("{COUNT} coins are waiting");
}
