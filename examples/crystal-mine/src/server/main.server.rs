//! Crystal Mine: click rocks for gems, sell them, buy better pickaxes.

mod rocks;
mod saves;

use roblox::*;
use saves::Saves;
use shared::{Gem, PROFILE, Refusal, Reply, Request, SHOP};
use std::cell::RefCell;
use std::rc::Rc;

const AUTOSAVE: f64 = 120.0;
const ROCKS: i32 = 5;

type Shared = Rc<RefCell<Saves>>;

fn add_leaderstats(player: &Player) {
    let stats = Folder::new();
    stats.set_name("leaderstats");
    let coins = IntValue::new();
    coins.set_name("Coins");
    coins.set_parent(&stats);
    stats.set_parent(player);
}

/// Shows a player what they own, after it changed.
fn show(player: &Player, saves: &Shared, remote: &RemoteEvent) {
    let mut saves = saves.borrow_mut();
    let Some(profile) = saves.get(player.user_id()) else { return };
    let coins = player.find::<Folder>("leaderstats").and_then(|s| s.find::<IntValue>("Coins"));
    if let Some(coins) = coins {
        coins.set_value(profile.coins);
    }
    remote.fire_client(player, profile.clone());
}

fn answer(player: &Player, request: Request, saves: &Shared) -> Reply {
    let mut saves = saves.borrow_mut();
    let Some(profile) = saves.get(player.user_id()) else {
        return Reply::Refused(Refusal::NotReady);
    };
    match request {
        Request::Sell => Reply::Sold { earned: profile.sell() },
        Request::Upgrade => match profile.upgrade() {
            Ok(pickaxe) => Reply::Upgraded { pickaxe: pickaxe.name.to_string() },
            Err(why) => Reply::Refused(why),
        },
    }
}

fn join(player: Player, saves: &Shared, remote: &RemoteEvent) {
    add_leaderstats(&player);
    let store = saves.borrow().store();
    match saves::load(&store, player.user_id()) {
        // They may have left while it loaded.
        Ok(profile) if player.parent().is_some() => {
            saves.borrow_mut().add(player.user_id(), profile);
            show(&player, saves, remote);
        }
        Ok(_) => {}
        Err(why) => {
            warn(&format!("couldn't load {player}: {why}"));
            player.kick_with("Your progress couldn't be loaded. Please join again.");
        }
    }
}

fn save_all(saves: &Shared) {
    let store = saves.borrow().store();
    let users = saves.borrow().users();
    for user in users {
        // Each save takes a while. Whoever left by now was saved then, and
        // what they had before must not replace it.
        let profile = saves.borrow_mut().get(user).cloned();
        if let Some(profile) = profile {
            saves::save(&store, user, &profile);
        }
    }
}

fn main() {
    let saves: Shared = Rc::new(RefCell::new(Saves::new()));
    let remote = RemoteEvent::new();
    remote.set_name(PROFILE);
    remote.set_parent(&ReplicatedStorage::service());

    let shop = RemoteFunction::new();
    shop.set_name(SHOP);
    let of_shop = saves.clone();
    shop.set_on_server_invoke(move |player, request: Request| {
        let reply = answer(&player, request, &of_shop);
        show(&player, &of_shop, &remote);
        reply
    });
    shop.set_parent(&ReplicatedStorage::service());

    let players = Players::service();
    let of_join = saves.clone();
    players.player_added().connect(move |player| join(player, &of_join, &remote));
    for player in players.get_players() {
        let saves = saves.clone();
        task::spawn(move || join(player, &saves, &remote));
    }
    let of_leave = saves.clone();
    players.player_removing().connect(move |player| {
        let left = of_leave.borrow_mut().remove(player.user_id());
        if let Some(profile) = left {
            let store = of_leave.borrow().store();
            saves::save(&store, player.user_id(), &profile);
        }
    });

    let of_mine = saves.clone();
    let mine = move |player: &Player| {
        let mut saves = of_mine.borrow_mut();
        match saves.get(player.user_id()) {
            Some(profile) if !profile.bag_is_full() => profile.pickaxe().power,
            _ => 0,
        }
    };
    let of_find = saves.clone();
    let found = move |player: &Player, gem: Gem| {
        if let Some(profile) = of_find.borrow_mut().get(player.user_id()) {
            profile.gems.push(gem);
        }
        show(player, &of_find, &remote);
    };
    let random = Random::new();
    for x in 0..ROCKS {
        for z in 0..ROCKS {
            let position = Vector3::new(x as f64 * 10.0 - 20.0, 2.0, z as f64 * 10.0 + 20.0);
            rocks::spawn(position, random, mine.clone(), found.clone());
        }
    }

    let of_close = saves.clone();
    game().bind_to_close(move || save_all(&of_close));
    loop {
        task::wait(AUTOSAVE);
        save_all(&saves);
    }
}
