//# no main
use roblox::*;
fn helper() {}
//# client only
use roblox::*;
fn main() { let me = Players::service().local_player(); println!("{me}"); }
//# misspelled property
use roblox::*;
fn main() { let p = Part::new(); p.set_anchord(true); }
//# misspelled class
use roblox::*;
fn main() { let p = Prat::new(); }
//# misspelled enum item
use roblox::*;
fn main() { let m = Enum::Material::Neom; }
//# wrong class
use roblox::*;
fn main() { let s = Sound::new(); let m = Model::new(); m.set_primary_part(&s); }
//# read only
use roblox::*;
fn main() { let p = Part::new(); p.set_mass(5.0); }
//# not creatable
use roblox::*;
fn main() { let p = BasePart::new(); }
//# luau's name
use roblox::*;
fn main() { workspace().FindFirstChild("a"); }
//# property without parentheses
use roblox::*;
fn main() { let n = Part::new().name; }
//# a vector's part
use roblox::*;
fn main() { let mut v = Vector3::zero(); v.x = 5.0; }
//# a vector as a struct
use roblox::*;
fn main() { let v = Vector3 { x: 1.0, y: 2.0, z: 3.0 }; }
//# match on an enum
use roblox::*;
fn main() { match Part::new().shape() { Enum::PartType::Ball => {} Enum::PartType::Block => {} } }
//# closure in a remote
use roblox::*;
fn main() { RemoteEvent::new().fire_all_clients(|| 1); }
//# whole numbers as keys
use roblox::*;
use std::collections::HashMap;
fn main() { let m: HashMap<i32, i32> = HashMap::new(); RemoteEvent::new().fire_all_clients(&m); }
//# none in a list
use roblox::*;
fn main() { RemoteEvent::new().fire_all_clients(vec![Some(1), None]); }
//# none inside a struct's list
use roblox::*;
struct S { all: Vec<Option<i32>> }
fn main() { RemoteEvent::new().fire_all_clients(S { all: vec![] }); }
//# saving a vector
use roblox::*;
fn main() { let s = DataStoreService::service().get_data_store("a"); let r = s.set_async("k", &Vector3::zero()); }
//# saving an instance
use roblox::*;
struct S { part: Part }
fn main() { let s = DataStoreService::service().get_data_store("a"); let r = s.set_async("k", &S { part: Part::new() }); }
//# table as an attribute
use roblox::*;
fn main() { Part::new().set_attribute("a", vec![1, 2]); }
//# event with too few parameters
use roblox::*;
fn main() { Part::new().touched().connect(|| {}); }
