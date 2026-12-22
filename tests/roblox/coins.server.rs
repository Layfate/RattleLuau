// Coins that players collect, with their totals saved.
use roblox::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

const COIN_VALUE: i64 = 5;
const SPIN: f64 = 2.0;
const GOLD: Color3 = Color3::from_rgb(255, 200, 40);
const SPAWN: Vector3 = Vector3::new(0.0, 5.0, 0.0);

#[derive(Clone, Debug, PartialEq)]
struct Save {
    coins: i64,
    items: Vec<Item>,
    best: HashMap<String, f64>,
    title: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
enum Item {
    Hat,
    Sword { damage: i32 },
    Potion(i32, String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Request {
    Buy(i32),
    Sell { slot: usize },
    Leave,
}

impl Default for Save {
    fn default() -> Save {
        Save { coins: 0, items: vec![Item::Hat], best: HashMap::new(), title: None }
    }
}

type Saves = Rc<RefCell<HashMap<i64, Save>>>;

fn key(player: &Player) -> String {
    format!("player_{}", player.user_id())
}

fn load(player: &Player, store: &DataStore) -> Save {
    match store.get_async::<Save>(&key(player)) {
        Ok(Some(save)) => save,
        Ok(None) => Save::default(),
        Err(why) => {
            warn(&format!("couldn't load {}: {why}", player.name()));
            Save::default()
        }
    }
}

fn add_stats(player: &Player, coins: i64) {
    let stats = Folder::new();
    stats.set_name("leaderstats");
    let value = IntValue::new();
    value.set_name("Coins");
    value.set_value(coins);
    value.set_parent(&stats);
    stats.set_parent(player);
}

fn spawn_coin(place: Vector3, saves: &Saves) {
    let coin = Part::new();
    coin.set_size(Vector3::new(1.0, 1.0, 1.0) * 2.0);
    coin.set_color(GOLD);
    coin.set_material(Enum::Material::Neon);
    coin.set_cframe(CFrame::from_position(place + SPAWN));
    coin.set_anchored(true);
    coin.set_parent(&workspace());

    let saves = saves.clone();
    let this = coin;
    let mut taken = false;
    coin.touched().connect(move |hit| {
        let Some(character) = hit.parent() else { return };
        let Some(player) = Players::service().get_player_from_character(&character) else { return };
        if taken {
            return;
        }
        taken = true;
        let mut saves = saves.borrow_mut();
        if let Some(save) = saves.get_mut(&player.user_id()) {
            save.coins += COIN_VALUE;
            if let Some(value) = player.find::<Folder>("leaderstats").and_then(|s| s.find::<IntValue>("Coins")) {
                value.set_value(save.coins);
            }
        }
        this.destroy();
    });
    RunService::service().heartbeat().connect(move |step| {
        coin.set_cframe(coin.cframe() * CFrame::angles(0.0, SPIN * step, 0.0));
    });
}

fn main() {
    let store = DataStoreService::service().get_data_store("Saves");
    let saves: Saves = Rc::new(RefCell::new(HashMap::new()));

    let all = saves.clone();
    Players::service().player_added().connect(move |player| {
        let save = load(&player, &store);
        add_stats(&player, save.coins);
        println!("{} has {:?}", player, save.items);
        all.borrow_mut().insert(player.user_id(), save);
    });

    let all = saves.clone();
    Players::service().player_removing().connect(move |player| {
        if let Some(save) = all.borrow_mut().remove(&player.user_id())
            && let Err(why) = store.set_async(&key(&player), &save)
        {
            warn(&why);
        }
    });

    let remote = ReplicatedStorage::service().wait_for::<RemoteEvent>("Shop");
    remote.on_server_event(move |player, request: Request| match request {
        Request::Buy(id) if id > 0 => remote.fire_client(&player, (id, true)),
        Request::Sell { slot } => remote.fire_all_clients((slot as i32, false)),
        Request::Buy(_) | Request::Leave => println!("{player} left the shop"),
    });

    for i in 0..10 {
        spawn_coin(Vector3::new(i as f64 * 4.0, 0.0, 0.0), &saves);
        task::wait(0.5);
    }
}
