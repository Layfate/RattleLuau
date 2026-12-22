// A bit of everything: rounds, tags, attributes, tweens, asking the server, modules in Luau.
use roblox::*;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Team {
    Red,
    Blue,
}

#[derive(Clone, Debug, PartialEq)]
enum Phase {
    Lobby { waiting: usize },
    Fight(f64),
    Over(Option<Team>),
}

impl fmt::Display for Phase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Phase::Lobby { waiting } => write!(f, "waiting for {waiting} more"),
            Phase::Fight(left) => write!(f, "{left:.0} s left"),
            Phase::Over(Some(team)) => write!(f, "{team:?} won"),
            Phase::Over(None) => f.write_str("a draw"),
        }
    }
}

trait Weapon {
    fn name(&self) -> String;
    fn damage(&self, distance: f64) -> f64;
}
struct Bow;
struct Axe {
    sharp: bool,
}
impl Weapon for Bow {
    fn name(&self) -> String {
        "bow".to_string()
    }
    fn damage(&self, distance: f64) -> f64 {
        10.0 - distance / 10.0
    }
}
impl Weapon for Axe {
    fn name(&self) -> String {
        format!("{}axe", if self.sharp { "sharp " } else { "" })
    }
    fn damage(&self, distance: f64) -> f64 {
        if distance > 5.0 { 0.0 } else if self.sharp { 30.0 } else { 20.0 }
    }
}

struct Arena {
    phase: Phase,
    teams: HashMap<i64, Team>,
    scores: BTreeMap<Team, u32>,
    weapons: Vec<Box<dyn Weapon>>,
}

impl Arena {
    fn join(&mut self, player: &Player) -> Team {
        let red = self.teams.values().filter(|t| **t == Team::Red).count();
        let team = if red * 2 > self.teams.len() { Team::Blue } else { Team::Red };
        self.teams.insert(player.user_id(), team);
        if let Phase::Lobby { waiting } = &mut self.phase {
            *waiting = waiting.saturating_sub(1);
            if *waiting == 0 {
                self.phase = Phase::Fight(3.0);
            }
        }
        player.set_attribute("Team", format!("{team:?}"));
        player.set_attribute("Joined", Vector3::new(1.0, 2.0, 3.0));
        team
    }

    fn hit(&mut self, player: &Player, weapon: usize, distance: f64) -> Result<f64, String> {
        let team = self.teams.get(&player.user_id()).ok_or_else(|| format!("{player} isn't in a team"))?;
        let weapon = self.weapons.get(weapon).ok_or("no such weapon")?;
        let damage = weapon.damage(distance);
        *self.scores.entry(*team).or_default() += damage as u32;
        println!("{player} hits with a {} for {damage}", weapon.name());
        Ok(damage)
    }

    fn winner(&self) -> Option<Team> {
        let best = self.scores.values().max()?;
        let mut first = self.scores.iter().filter(|(_, s)| *s == best).map(|(t, _)| *t);
        let team = first.next();
        if first.next().is_some() { None } else { team }
    }
}

fn find_doors() -> Vec<Part> {
    workspace().get_descendants().iter().filter(|i| i.has_tag("Door")).filter_map(|i| i.cast::<Part>()).collect()
}

fn open(door: &Part) {
    let goals = Dictionary::new();
    goals.set("Position", door.position() + Vector3::y_axis() * door.size().y);
    goals.set("Transparency", 0.5);
    let info = TweenInfo::with_style(0.5, Enum::EasingStyle::Quad, Enum::EasingDirection::Out);
    TweenService::service().create(door, info, &goals).play();
}

fn main() {
    let arena = Arena {
        phase: Phase::Lobby { waiting: 2 },
        teams: HashMap::new(),
        scores: BTreeMap::new(),
        weapons: vec![Box::new(Bow), Box::new(Axe { sharp: true })],
    };
    let arena = Rc::new(RefCell::new(arena));

    for n in 1..=2 {
        let door = Part::new();
        door.set_name(&format!("Door{n}"));
        door.set_size(Vector3::new(4.0, 8.0, 1.0));
        door.add_tag("Door");
        door.set_parent(&workspace());
    }
    let copy = workspace().find::<Part>("Door1").expect("a door").clone();
    copy.set_name("Copy");
    println!("{copy} is in {:?}, a {}", copy.parent(), copy.class_name());

    let game_over = Rc::new(Cell::new(false));
    let joined = arena.clone();
    Players::service().player_added().connect(move |player| {
        let team = joined.borrow_mut().join(&player);
        println!("{player} is {team:?}: {}", joined.borrow().phase);
    });

    let ask = RemoteFunction::new();
    ask.set_name("Hit");
    ask.set_parent(&ReplicatedStorage::service());
    let hits = arena.clone();
    ask.set_on_server_invoke(move |player, (weapon, distance): (usize, f64)| {
        hits.borrow_mut().hit(&player, weapon, distance)
    });

    let done = BindableEvent::new();
    let over = game_over.clone();
    done.on_event(move |(team, scores): (Option<Team>, Vec<u32>)| {
        over.set(true);
        println!("done: {team:?} {scores:?}");
    });

    let clock = task::spawn(|| loop {
        task::wait(1.0);
        println!("tick");
    });
    while !game_over.get() {
        task::wait(0.5);
        let mut arena = arena.borrow_mut();
        let left = match arena.phase {
            Phase::Fight(left) => left - 0.5,
            _ => continue,
        };
        arena.phase = if left > 0.0 { Phase::Fight(left) } else { Phase::Over(arena.winner()) };
        println!("{}", arena.phase);
        if let Phase::Over(team) = &arena.phase {
            done.fire((*team, arena.scores.values().copied().collect::<Vec<u32>>()));
        }
    }
    task::cancel(&clock);

    for door in find_doors() {
        open(&door);
        println!("{door} at {} is {} see-through", door.position(), door.transparency());
    }

    // Data that goes out and comes back.
    let http = HttpService::service();
    let seen: HashSet<String> = ["a", "b"].iter().map(|s| s.to_string()).collect();
    let text = http.json_encode(&(seen.clone(), arena.borrow().phase.clone())).unwrap();
    let back: Result<(HashSet<String>, Phase), String> = http.json_decode(&text);
    println!("{}", back.is_ok_and(|(s, p)| s == seen && p == Phase::Over(Some(Team::Red))));
    println!("{:?}", http.json_decode::<Vec<i32>>("nonsense"));

    let store = DataStoreService::service().get_data_store("Wins");
    for _ in 0..2 {
        let now = store.update_async("red", |old: Option<Vec<i32>>| {
            let mut all = old.unwrap_or_default();
            all.push(all.len() as i32);
            Some(all)
        });
        println!("{now:?}");
    }
    println!("{:?} {:?}", store.increment_async("count", 5), store.get_async::<i32>("none"));
    println!("{:?}", store.get_async::<String>("red"));

    // Modules in Luau.
    let module = ServerStorage::service().wait_for::<ModuleScript>("Prices");
    let prices = require(&module).to::<Dictionary>().expect("a table");
    let mut keys = prices.keys();
    keys.sort();
    let price = prices.get::<Function>("price").expect("a function");
    println!("{keys:?} {:?} {:?}", price.call::<_, i32>(("hat", 2)), price.call::<_, String>(("hat", 2)));
    println!("{:?}", price.call::<_, i32>("crash").map_err(|e| e.contains("no price")));

    let part = Part::new();
    part.set_attribute("Speed", 5);
    println!("{:?} {:?}", part.get_attribute::<i32>("Speed"), part.get_attribute::<String>("Speed"));
    println!("{:?}", part.is_a::<BasePart>() && !part.is_a::<Model>());
    let random = Random::with_seed(1);
    let rolls: Vec<i32> = (0..100).map(|_| random.next_integer(1, 6)).collect();
    println!("{}", rolls.iter().all(|r| (1..=6).contains(r)) && random.pick(&rolls).is_some());
    let empty: [i32; 0] = [];
    println!("{:?}", random.pick(&empty));
    println!("{:?}", pcall(|| rolls[200]).is_err());

    let shape = part.shape();
    let word = match shape {
        Enum::PartType::Ball => "round",
        Enum::PartType::Block | Enum::PartType::Wedge => "flat",
        _ => "odd",
    };
    println!("{shape:?} {} {word} {}", shape.name(), shape == Enum::PartType::Ball);
    let mut v = Vector3::new(1.0, 2.0, 2.0);
    v += Vector3::one();
    v *= 2.0;
    println!("{v} {} {:?}", (v - Vector3::one()).magnitude(), 2.0 * -v);
}
