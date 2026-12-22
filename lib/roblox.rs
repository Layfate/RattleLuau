// Roblox for Rust: the parts written by hand. `roblox_api.rs` has the rest.
//
// This is both a real crate, which `cargo check` and rust-analyzer read, and
// the library that RattleLuau compiles. `luau!` holds the Luau to write.

use std::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Sub, SubAssign};

// Globals

/// The `game`.
pub fn game() -> DataModel { luau!("game") }
/// The `workspace`, with everything in the 3D world.
pub fn workspace() -> Workspace { luau!("workspace") }
/// This script.
pub fn script() -> LuaSourceContainer { luau!("script") }
/// Writes a warning to the output.
pub fn warn(text: &str) { luau!("warn($text)") }
/// Seconds since some moment, for measuring time.
pub fn clock() -> f64 { luau!("os.clock()") }
/// Seconds since 1970.
pub fn unix_time() -> i64 { luau!("os.time()") }
/// Smooth noise between about -1 and 1.
pub fn noise(x: f64, y: f64, z: f64) -> f64 { luau!("math.noise($x, $y, $z)") }
/// Runs `f`. A panic or a Roblox error in it becomes an `Err` with the message.
pub fn pcall<T, F: FnOnce() -> T>(f: F) -> Result<T, String> { luau!("rt.pcall($f)") }

/// Roblox's scheduler.
pub mod task {
    use super::Thread;
    /// Waits for some seconds, and gives the time it took.
    pub fn wait(seconds: f64) -> f64 { luau!("task.wait($seconds)") }
    /// Runs `f` now, beside this code, until it first waits.
    pub fn spawn<F: FnOnce() + 'static>(f: F) -> Thread { luau!("task.spawn($f)") }
    /// Runs `f` at the end of this step.
    pub fn defer<F: FnOnce() + 'static>(f: F) -> Thread { luau!("task.defer($f)") }
    /// Runs `f` after some seconds.
    pub fn delay<F: FnOnce() + 'static>(seconds: f64, f: F) -> Thread { luau!("task.delay($seconds, $f)") }
    /// Stops code that `spawn`, `defer` or `delay` started.
    pub fn cancel(thread: &Thread) { luau!("task.cancel($thread)") }
}

/// Code that `task` runs.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Thread(());

// Values of any type

/// What a remote, an attribute or a data store can carry: numbers, text,
/// `bool`, Roblox's own types, and structs, enums, lists, tuples and maps of
/// those. Anything else is an error when the script is built.
pub trait Data {}
impl<T> Data for T {}

/// A Luau value of any type, or none.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Variant(());
impl Variant {
    pub fn new<T: Data + 'static>(value: T) -> Variant { luau!("$send(value, T, any)") }
    pub fn none() -> Variant { luau!("nil") }
    pub fn is_none(&self) -> bool { luau!("$self == nil") }
    /// The value, if it is a `T`.
    pub fn to<T: Data>(&self) -> Option<T> { luau!("rt.read_or_nil($self, $reader(T, any))") }
    /// The name that Luau's `typeof` gives.
    pub fn type_name(&self) -> String { luau!("typeof($self)") }
}

/// A Luau table with text keys, as many Roblox calls take or give.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Dictionary(());
impl Dictionary {
    pub fn new() -> Dictionary { luau!("{}") }
    pub fn set<T: Data + 'static>(&self, key: &str, value: T) { luau!("$self[$key] = $send(value, T, any)") }
    pub fn remove(&self, key: &str) { luau!("$self[$key] = nil") }
    /// The value, if there is one and it is a `T`.
    pub fn get<T: Data>(&self, key: &str) -> Option<T> { luau!("rt.read_or_nil($self[$key], $reader(T, any))") }
    pub fn keys(&self) -> Vec<String> { luau!("rt.text_keys($self)") }
}

/// A function from a script in Luau.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Function(());
impl Function {
    /// Calls it with one value, or with a tuple of several. A Luau error, or
    /// a result that isn't an `R`, is an `Err`.
    pub fn call<T: Data, R: Data>(&self, args: T) -> Result<R, String> {
        luau!("rt.answer($reader(R, args), $count(R), pcall($self, $send(args, T, args)))")
    }
}

/// What a ModuleScript in Luau returns: often `require(&m).to::<Dictionary>()`.
pub fn require(module: &ModuleScript) -> Variant { luau!("require($module)") }

// Events

/// An event, with what it passes to its handlers.
pub struct Signal<A> { _args: std::marker::PhantomData<A> }

/// A handler's connection to an event.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Connection(());
impl Connection {
    pub fn connected(&self) -> bool { luau!("$self.Connected") }
    pub fn disconnect(&self) { luau!("$self:Disconnect()") }
}

// Instances

impl Object {
    /// Whether this is a `T`, or inherits from it.
    pub fn is_a<T: Class>(&self) -> bool { luau!("$self:IsA($class(T))") }
    /// This as a `T`, if it is one.
    pub fn cast<T: Class>(&self) -> Option<T> { luau!("if $self:IsA($class(T)) then $self else nil") }
    /// Fires when the property, named as in Roblox, changes.
    pub fn get_property_changed_signal(&self, property: &str) -> Signal<()> { luau!("$self:GetPropertyChangedSignal($property)") }
    /// Fires with the name of each property that changes.
    pub fn changed(&self) -> Signal<(String,)> { luau!("$self.Changed") }
}

impl Instance {
    /// This as a plain `Instance`.
    pub fn instance(&self) -> Instance { luau!("$self") }
    pub fn parent(&self) -> Option<Instance> { luau!("$self.Parent") }
    pub fn set_parent(&self, parent: &Instance) { luau!("$self.Parent = $parent") }
    pub fn clear_parent(&self) { luau!("$self.Parent = nil") }

    pub fn find_first_child(&self, name: &str) -> Option<Instance> { luau!("$self:FindFirstChild($name)") }
    /// The first with the name among all that are inside.
    pub fn find_first_descendant(&self, name: &str) -> Option<Instance> { luau!("$self:FindFirstChild($name, true)") }
    /// The first child of exactly the class `T`.
    pub fn find_first_child_of_class<T: Class>(&self) -> Option<T> { luau!("$self:FindFirstChildOfClass($class(T))") }
    /// The first child that is a `T` or inherits from it.
    pub fn find_first_child_which_is_a<T: Class>(&self) -> Option<T> { luau!("$self:FindFirstChildWhichIsA($class(T))") }
    pub fn find_first_ancestor(&self, name: &str) -> Option<Instance> { luau!("$self:FindFirstAncestor($name)") }
    pub fn find_first_ancestor_of_class<T: Class>(&self) -> Option<T> { luau!("$self:FindFirstAncestorOfClass($class(T))") }
    pub fn find_first_ancestor_which_is_a<T: Class>(&self) -> Option<T> { luau!("$self:FindFirstAncestorWhichIsA($class(T))") }
    /// Waits until the child is there.
    pub fn wait_for_child(&self, name: &str) -> Instance { luau!("$self:WaitForChild($name)") }
    /// Waits until the child is there, for at most some seconds.
    pub fn wait_for_child_timeout(&self, name: &str, seconds: f64) -> Option<Instance> { luau!("$self:WaitForChild($name, $seconds)") }

    /// The child with this name, if it is a `T`.
    pub fn find<T: Class>(&self, name: &str) -> Option<T> { luau!("rt.find($self, $name, $class(T))") }
    /// Waits for the child with this name, and panics if it isn't a `T`.
    pub fn wait_for<T: Class>(&self, name: &str) -> T { luau!("rt.wait_for($self, $name, $class(T))") }

    /// The attribute, if it is there and is a `T`.
    pub fn get_attribute<T: Data>(&self, name: &str) -> Option<T> { luau!("rt.read_or_nil($self:GetAttribute($name), $reader(T, attribute))") }
    pub fn set_attribute<T: Data>(&self, name: &str, value: T) { luau!("$self:SetAttribute($name, $send(value, T, attribute))") }
    pub fn clear_attribute(&self, name: &str) { luau!("$self:SetAttribute($name, nil)") }
    pub fn get_attributes(&self) -> Dictionary { luau!("$self:GetAttributes()") }
    pub fn get_attribute_changed_signal(&self, name: &str) -> Signal<()> { luau!("$self:GetAttributeChangedSignal($name)") }
}

impl Players {
    /// The player whose device this runs on. Only for client scripts.
    pub fn local_player(&self) -> Player { luau!("@client $self.LocalPlayer") }
    /// The player whose character this is. Any instance will do, such as the
    /// parent of a part that touched something.
    pub fn get_player_from_character(&self, character: &Instance) -> Option<Player> { luau!("rt.player_of($self, $character)") }
}

impl DataModel {
    /// Runs `f` before the server shuts down.
    pub fn bind_to_close<F: FnMut() + 'static>(&self, f: F) { luau!("$self:BindToClose($f)") }
}

impl AnimationTrack {
    /// Fires with the marker's value when the animation reaches a marker with this name.
    pub fn get_marker_reached_signal(&self, name: &str) -> Signal<(String,)> { luau!("$self:GetMarkerReachedSignal($name)") }
}

impl BasePart {
    /// Whether `set_network_owner` would work here.
    pub fn can_set_network_ownership(&self) -> bool { luau!("($self:CanSetNetworkOwnership())") }
}

impl CollectionService {
    pub fn get_instance_added_signal(&self, tag: &str) -> Signal<(Instance,)> { luau!("$self:GetInstanceAddedSignal($tag)") }
    pub fn get_instance_removed_signal(&self, tag: &str) -> Signal<(Instance,)> { luau!("$self:GetInstanceRemovedSignal($tag)") }
}

impl RunService {
    pub fn bind_to_render_step<F: FnMut(f64) + 'static>(&self, name: &str, priority: i32, f: F) { luau!("$self:BindToRenderStep($name, $priority, $f)") }
}

impl ContextActionService {
    /// Calls `f` with the action's name, what happened and the input.
    pub fn bind_action<F: FnMut(String, Enum::UserInputState, InputObject) + 'static>(&self, name: &str, f: F, touch_button: bool, keys: &[Enum::KeyCode]) {
        luau!("$self:BindAction($name, $f, $touch_button, table.unpack($keys))")
    }
    /// As `bind_action`, before the actions with a lower priority.
    pub fn bind_action_at_priority<F: FnMut(String, Enum::UserInputState, InputObject) + 'static>(&self, name: &str, f: F, touch_button: bool, priority: i32, keys: &[Enum::KeyCode]) {
        luau!("$self:BindActionAtPriority($name, $f, $touch_button, $priority, table.unpack($keys))")
    }
}

/// What was bought, for `MarketplaceService::set_process_receipt`.
#[derive(Clone, PartialEq, Debug)]
pub struct ReceiptInfo {
    pub player_id: i64,
    pub product_id: i64,
    pub purchase_id: String,
    pub place_id_where_purchased: i64,
    pub currency_spent: i64,
    pub currency_type: Enum::CurrencyType,
}

impl MarketplaceService {
    /// Sets what grants the products that players buy.
    pub fn set_process_receipt<F: FnMut(ReceiptInfo) -> Enum::ProductPurchaseDecision + 'static>(&self, f: F) { luau!("$self.ProcessReceipt = $f") }
}

impl TextChatService {
    pub fn set_on_incoming_message<F: FnMut(TextChatMessage) -> Option<TextChatMessageProperties> + 'static>(&self, f: F) { luau!("$self.OnIncomingMessage = $f") }
}

// Between the server, the clients and other servers. A tuple goes as several
// arguments, so that scripts written in Luau fit.

//@each T: RemoteEvent UnreliableRemoteEvent
impl __T {
    pub fn fire_server<T: Data>(&self, data: T) { luau!("$self:FireServer($send(data, T, remote))") }
    pub fn fire_client<T: Data>(&self, player: &Player, data: T) { luau!("$self:FireClient($player, $send(data, T, remote))") }
    pub fn fire_all_clients<T: Data>(&self, data: T) { luau!("$self:FireAllClients($send(data, T, remote))") }
    /// Calls `f` with what a client sends, if it is a `T`. Anything else is
    /// dropped with a warning, so `f` can trust the type, but not the values.
    pub fn on_server_event<T: Data, F: FnMut(Player, T) + 'static>(&self, f: F) -> Connection {
        luau!("$self.OnServerEvent:Connect(rt.receive($self, $f, $reader(T, remote), $count(T), true))")
    }
    /// Calls `f` with what the server sends, if it is a `T`.
    pub fn on_client_event<T: Data, F: FnMut(T) + 'static>(&self, f: F) -> Connection {
        luau!("$self.OnClientEvent:Connect(rt.receive($self, $f, $reader(T, remote), $count(T), false))")
    }
}
//@end

impl BindableEvent {
    pub fn fire<T: Data>(&self, data: T) { luau!("$self:Fire($send(data, T, remote))") }
    /// Calls `f` with what is fired, if it is a `T`.
    pub fn on_event<T: Data, F: FnMut(T) + 'static>(&self, f: F) -> Connection {
        luau!("$self.Event:Connect(rt.receive($self, $f, $reader(T, remote), $count(T), false))")
    }
}

impl RemoteFunction {
    /// Asks the server, and waits for its answer.
    pub fn invoke_server<T: Data, R: Data>(&self, data: T) -> Result<R, String> {
        luau!("rt.answer($reader(R, remote), $count(R), pcall($self.InvokeServer, $self, $send(data, T, remote)))")
    }
    /// Answers the clients' `invoke_server`. What isn't a `T` gets an error.
    pub fn set_on_server_invoke<T: Data, R: Data, F: FnMut(Player, T) -> R + 'static>(&self, f: F) {
        luau!("$self.OnServerInvoke = rt.respond($self, $f, $reader(T, remote), $count(T), $writer(R, remote), $count(R), true)")
    }
}

impl RemoteFunction {
    /// Asks a client, and waits for its answer. A client may never answer, or lie.
    pub fn invoke_client<T: Data, R: Data>(&self, player: &Player, data: T) -> Result<R, String> {
        luau!("rt.answer($reader(R, remote), $count(R), pcall($self.InvokeClient, $self, $player, $send(data, T, remote)))")
    }
    /// Answers the server's `invoke_client`.
    pub fn set_on_client_invoke<T: Data, R: Data, F: FnMut(T) -> R + 'static>(&self, f: F) {
        luau!("$self.OnClientInvoke = rt.respond($self, $f, $reader(T, remote), $count(T), $writer(R, remote), $count(R), false)")
    }
}

impl BindableFunction {
    pub fn invoke<T: Data, R: Data>(&self, data: T) -> Result<R, String> {
        luau!("rt.answer($reader(R, remote), $count(R), pcall($self.Invoke, $self, $send(data, T, remote)))")
    }
    pub fn set_on_invoke<T: Data, R: Data, F: FnMut(T) -> R + 'static>(&self, f: F) {
        luau!("$self.OnInvoke = rt.respond($self, $f, $reader(T, remote), $count(T), $writer(R, remote), $count(R), false)")
    }
}

/// What is saved is checked when it is loaded: a value that isn't a `T` is an `Err`.
impl GlobalDataStore {
    /// Loads a value. `Ok(None)` means that nothing is saved.
    pub fn get_async<T: Data>(&self, key: &str) -> Result<Option<T>, String> { luau!("rt.load_data($self, $key, $reader(T, json))") }
    pub fn set_async<T: Data>(&self, key: &str, value: &T) -> Result<(), String> { luau!("rt.try($self, \"SetAsync\", $key, $send(value, T, json))") }
    /// Changes a value safely, even if two servers do it at once. `None` cancels.
    pub fn update_async<T: Data, F: FnMut(Option<T>) -> Option<T>>(&self, key: &str, f: F) -> Result<Option<T>, String> { luau!("rt.update($self, $key, $reader(T, json), $writer(T, json), $f)") }
    pub fn increment_async(&self, key: &str, by: i64) -> Result<i64, String> { luau!("rt.try($self, \"IncrementAsync\", $key, $by)") }
    pub fn remove_async(&self, key: &str) -> Result<(), String> { luau!("rt.try($self, \"RemoveAsync\", $key)") }
}

impl MessagingService {
    pub fn publish_async<T: Data>(&self, topic: &str, data: &T) -> Result<(), String> { luau!("rt.try($self, \"PublishAsync\", $topic, $send(data, T, json))") }
    /// Calls `f` with each message that is a `T`.
    pub fn subscribe_async<T: Data, F: FnMut(T) + 'static>(&self, topic: &str, f: F) -> Result<Connection, String> {
        luau!("rt.try($self, \"SubscribeAsync\", $topic, rt.message($topic, $f, $reader(T, json)))")
    }
}

impl HttpService {
    pub fn json_encode<T: Data>(&self, value: &T) -> Result<String, String> { luau!("rt.try($self, \"JSONEncode\", $send(value, T, json))") }
    pub fn json_decode<T: Data>(&self, text: &str) -> Result<T, String> { luau!("rt.answer($reader(T, json), nil, pcall($self.JSONDecode, $self, $text))") }
}

// Roblox's own types. Their numbers have the precision of an `f32`. They can't
// be changed in place: make a new one instead.

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Vector3 { pub x: f64, pub y: f64, pub z: f64 }
impl Vector3 {
    pub const fn new(x: f64, y: f64, z: f64) -> Vector3 { luau!("Vector3.new($x, $y, $z)", Vector3 { x: x, y: y, z: z }) }
    pub const fn zero() -> Vector3 { luau!("Vector3.zero", Vector3 { x: 0.0, y: 0.0, z: 0.0 }) }
    pub const fn one() -> Vector3 { luau!("Vector3.one", Vector3 { x: 1.0, y: 1.0, z: 1.0 }) }
    pub const fn x_axis() -> Vector3 { luau!("Vector3.xAxis", Vector3 { x: 1.0, y: 0.0, z: 0.0 }) }
    pub const fn y_axis() -> Vector3 { luau!("Vector3.yAxis", Vector3 { x: 0.0, y: 1.0, z: 0.0 }) }
    pub const fn z_axis() -> Vector3 { luau!("Vector3.zAxis", Vector3 { x: 0.0, y: 0.0, z: 1.0 }) }
    pub fn magnitude(&self) -> f64 { luau!("$self.Magnitude") }
    pub fn unit(&self) -> Vector3 { luau!("$self.Unit") }
    pub fn dot(&self, other: Vector3) -> f64 { luau!("$self:Dot($other)") }
    pub fn cross(&self, other: Vector3) -> Vector3 { luau!("$self:Cross($other)") }
    pub fn lerp(&self, goal: Vector3, alpha: f64) -> Vector3 { luau!("$self:Lerp($goal, $alpha)") }
    pub fn angle(&self, other: Vector3) -> f64 { luau!("$self:Angle($other)") }
    pub fn abs(&self) -> Vector3 { luau!("$self:Abs()") }
    pub fn floor(&self) -> Vector3 { luau!("$self:Floor()") }
    pub fn ceil(&self) -> Vector3 { luau!("$self:Ceil()") }
    pub fn sign(&self) -> Vector3 { luau!("$self:Sign()") }
    pub fn min(&self, other: Vector3) -> Vector3 { luau!("$self:Min($other)") }
    pub fn max(&self, other: Vector3) -> Vector3 { luau!("$self:Max($other)") }
    pub fn fuzzy_eq(&self, other: Vector3, epsilon: f64) -> bool { luau!("$self:FuzzyEq($other, $epsilon)") }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Vector2 { pub x: f64, pub y: f64 }
impl Vector2 {
    pub const fn new(x: f64, y: f64) -> Vector2 { luau!("Vector2.new($x, $y)", Vector2 { x, y }) }
    pub const fn zero() -> Vector2 { luau!("Vector2.zero", Vector2 { x: 0.0, y: 0.0 }) }
    pub const fn one() -> Vector2 { luau!("Vector2.one", Vector2 { x: 1.0, y: 1.0 }) }
    pub fn magnitude(&self) -> f64 { luau!("$self.Magnitude") }
    pub fn unit(&self) -> Vector2 { luau!("$self.Unit") }
    pub fn dot(&self, other: Vector2) -> f64 { luau!("$self:Dot($other)") }
    pub fn cross(&self, other: Vector2) -> f64 { luau!("$self:Cross($other)") }
    pub fn lerp(&self, goal: Vector2, alpha: f64) -> Vector2 { luau!("$self:Lerp($goal, $alpha)") }
}

//@each T: Vector3 Vector2
impl Add for __T { type Output = __T; fn add(self, other: __T) -> __T { luau!("$self + $other") } }
impl Sub for __T { type Output = __T; fn sub(self, other: __T) -> __T { luau!("$self - $other") } }
impl Mul for __T { type Output = __T; fn mul(self, other: __T) -> __T { luau!("$self * $other") } }
impl Div for __T { type Output = __T; fn div(self, other: __T) -> __T { luau!("$self / $other") } }
impl Mul<f64> for __T { type Output = __T; fn mul(self, by: f64) -> __T { luau!("$self * $by") } }
impl Div<f64> for __T { type Output = __T; fn div(self, by: f64) -> __T { luau!("$self / $by") } }
impl Mul<__T> for f64 { type Output = __T; fn mul(self, by: __T) -> __T { luau!("$self * $by") } }
impl Neg for __T { type Output = __T; fn neg(self) -> __T { luau!("-$self") } }
impl AddAssign for __T { fn add_assign(&mut self, other: __T) { *self = *self + other; } }
impl SubAssign for __T { fn sub_assign(&mut self, other: __T) { *self = *self - other; } }
impl MulAssign<f64> for __T { fn mul_assign(&mut self, by: f64) { *self = *self * by; } }
impl DivAssign<f64> for __T { fn div_assign(&mut self, by: f64) { *self = *self / by; } }
//@end

/// A place and a rotation.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct CFrame { pub position: Vector3, pub x: f64, pub y: f64, pub z: f64 }
impl CFrame {
    pub const fn new(x: f64, y: f64, z: f64) -> CFrame { luau!("CFrame.new($x, $y, $z)", CFrame { position: Vector3 { x, y, z }, x, y, z }) }
    pub const fn from_position(position: Vector3) -> CFrame { luau!("CFrame.new($position)", CFrame { position, x: position.x, y: position.y, z: position.z }) }
    pub const fn identity() -> CFrame { luau!("CFrame.identity", CFrame { position: Vector3 { x: 0.0, y: 0.0, z: 0.0 }, x: 0.0, y: 0.0, z: 0.0 }) }
    /// At `at`, facing `target`.
    pub fn look_at(at: Vector3, target: Vector3) -> CFrame { luau!("CFrame.lookAt($at, $target)") }
    pub fn look_at_with(at: Vector3, target: Vector3, up: Vector3) -> CFrame { luau!("CFrame.lookAt($at, $target, $up)") }
    pub fn look_along(at: Vector3, direction: Vector3) -> CFrame { luau!("CFrame.lookAlong($at, $direction)") }
    /// Angles in radians, applied in the order Z, Y, X.
    pub fn angles(x: f64, y: f64, z: f64) -> CFrame { luau!("CFrame.Angles($x, $y, $z)") }
    pub fn from_orientation(x: f64, y: f64, z: f64) -> CFrame { luau!("CFrame.fromOrientation($x, $y, $z)") }
    pub fn from_axis_angle(axis: Vector3, radians: f64) -> CFrame { luau!("CFrame.fromAxisAngle($axis, $radians)") }
    pub fn from_matrix(position: Vector3, x: Vector3, y: Vector3, z: Vector3) -> CFrame { luau!("CFrame.fromMatrix($position, $x, $y, $z)") }
    /// Without the position.
    pub fn rotation(&self) -> CFrame { luau!("$self.Rotation") }
    pub fn look_vector(&self) -> Vector3 { luau!("$self.LookVector") }
    pub fn right_vector(&self) -> Vector3 { luau!("$self.RightVector") }
    pub fn up_vector(&self) -> Vector3 { luau!("$self.UpVector") }
    pub fn inverse(&self) -> CFrame { luau!("$self:Inverse()") }
    pub fn lerp(&self, goal: CFrame, alpha: f64) -> CFrame { luau!("$self:Lerp($goal, $alpha)") }
    pub fn orthonormalize(&self) -> CFrame { luau!("$self:Orthonormalize()") }
    pub fn to_world_space(&self, other: CFrame) -> CFrame { luau!("$self:ToWorldSpace($other)") }
    pub fn to_object_space(&self, other: CFrame) -> CFrame { luau!("$self:ToObjectSpace($other)") }
    pub fn point_to_world_space(&self, point: Vector3) -> Vector3 { luau!("$self:PointToWorldSpace($point)") }
    pub fn point_to_object_space(&self, point: Vector3) -> Vector3 { luau!("$self:PointToObjectSpace($point)") }
    pub fn vector_to_world_space(&self, vector: Vector3) -> Vector3 { luau!("$self:VectorToWorldSpace($vector)") }
    pub fn vector_to_object_space(&self, vector: Vector3) -> Vector3 { luau!("$self:VectorToObjectSpace($vector)") }
    pub fn to_euler_angles_xyz(&self) -> (f64, f64, f64) { luau!("{ $self:ToEulerAnglesXYZ() }") }
    pub fn to_orientation(&self) -> (f64, f64, f64) { luau!("{ $self:ToOrientation() }") }
}
impl Mul for CFrame { type Output = CFrame; fn mul(self, other: CFrame) -> CFrame { luau!("$self * $other") } }
impl Mul<Vector3> for CFrame { type Output = Vector3; fn mul(self, point: Vector3) -> Vector3 { luau!("$self * $point") } }
impl Add<Vector3> for CFrame { type Output = CFrame; fn add(self, by: Vector3) -> CFrame { luau!("$self + $by") } }
impl Sub<Vector3> for CFrame { type Output = CFrame; fn sub(self, by: Vector3) -> CFrame { luau!("$self - $by") } }

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Color3 { pub r: f64, pub g: f64, pub b: f64 }
impl Color3 {
    /// Each part from 0 to 1.
    pub const fn new(r: f64, g: f64, b: f64) -> Color3 { luau!("Color3.new($r, $g, $b)", Color3 { r, g, b }) }
    /// Each part from 0 to 255.
    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Color3 { luau!("Color3.fromRGB($r, $g, $b)", Color3 { r: r as f64 / 255.0, g: g as f64 / 255.0, b: b as f64 / 255.0 }) }
    pub fn from_hsv(h: f64, s: f64, v: f64) -> Color3 { luau!("Color3.fromHSV($h, $s, $v)") }
    /// From text such as `#ff8800`.
    pub fn from_hex(hex: &str) -> Color3 { luau!("Color3.fromHex($hex)") }
    pub fn lerp(&self, goal: Color3, alpha: f64) -> Color3 { luau!("$self:Lerp($goal, $alpha)") }
    pub fn to_hsv(&self) -> (f64, f64, f64) { luau!("{ $self:ToHSV() }") }
    pub fn to_hex(&self) -> String { luau!("$self:ToHex()") }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct UDim { pub scale: f64, pub offset: i32 }
impl UDim { pub const fn new(scale: f64, offset: i32) -> UDim { luau!("UDim.new($scale, $offset)", UDim { scale, offset }) } }

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct UDim2 { pub x: UDim, pub y: UDim }
impl UDim2 {
    pub const fn new(x_scale: f64, x_offset: i32, y_scale: f64, y_offset: i32) -> UDim2 { luau!("UDim2.new($x_scale, $x_offset, $y_scale, $y_offset)", UDim2 { x: UDim { scale: x_scale, offset: x_offset }, y: UDim { scale: y_scale, offset: y_offset } }) }
    pub const fn from_scale(x: f64, y: f64) -> UDim2 { luau!("UDim2.fromScale($x, $y)", UDim2 { x: UDim { scale: x, offset: 0 }, y: UDim { scale: y, offset: 0 } }) }
    pub const fn from_offset(x: i32, y: i32) -> UDim2 { luau!("UDim2.fromOffset($x, $y)", UDim2 { x: UDim { scale: 0.0, offset: x }, y: UDim { scale: 0.0, offset: y } }) }
    pub fn lerp(&self, goal: UDim2, alpha: f64) -> UDim2 { luau!("$self:Lerp($goal, $alpha)") }
}
//@each T: UDim UDim2
impl Add for __T { type Output = __T; fn add(self, other: __T) -> __T { luau!("$self + $other") } }
impl Sub for __T { type Output = __T; fn sub(self, other: __T) -> __T { luau!("$self - $other") } }
//@end

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BrickColor { pub number: i32, pub color: Color3 }
impl BrickColor {
    /// By name, such as `"Bright red"`.
    pub fn new(name: &str) -> BrickColor { luau!("BrickColor.new($name)") }
    pub fn from_color(color: Color3) -> BrickColor { luau!("BrickColor.new($color)") }
    pub fn random() -> BrickColor { luau!("BrickColor.random()") }
    pub fn name(&self) -> String { luau!("$self.Name") }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct NumberRange { pub min: f64, pub max: f64 }
impl NumberRange { pub const fn new(min: f64, max: f64) -> NumberRange { luau!("NumberRange.new($min, $max)", NumberRange { min, max }) } }

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rect { pub min: Vector2, pub max: Vector2, pub width: f64, pub height: f64 }
impl Rect { pub fn new(min: Vector2, max: Vector2) -> Rect { luau!("Rect.new($min, $max)") } }

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Ray { pub origin: Vector3, pub direction: Vector3 }
impl Ray { pub fn new(origin: Vector3, direction: Vector3) -> Ray { luau!("Ray.new($origin, $direction)") } }

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Region3(());
impl Region3 {
    pub fn new(min: Vector3, max: Vector3) -> Region3 { luau!("Region3.new($min, $max)") }
    pub fn cframe(&self) -> CFrame { luau!("$self.CFrame") }
    pub fn size(&self) -> Vector3 { luau!("$self.Size") }
    pub fn expand_to_grid(&self, resolution: f64) -> Region3 { luau!("$self:ExpandToGrid($resolution)") }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Vector3int16 { pub x: i32, pub y: i32, pub z: i32 }
impl Vector3int16 { pub fn new(x: i32, y: i32, z: i32) -> Vector3int16 { luau!("Vector3int16.new($x, $y, $z)") } }

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Region3int16 { pub min: Vector3int16, pub max: Vector3int16 }
impl Region3int16 { pub fn new(min: Vector3int16, max: Vector3int16) -> Region3int16 { luau!("Region3int16.new($min, $max)") } }

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct NumberSequenceKeypoint { pub time: f64, pub value: f64, pub envelope: f64 }
impl NumberSequenceKeypoint { pub fn new(time: f64, value: f64) -> NumberSequenceKeypoint { luau!("NumberSequenceKeypoint.new($time, $value)") } }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct NumberSequence(());
impl NumberSequence {
    pub const fn new(value: f64) -> NumberSequence { luau!("NumberSequence.new($value)", NumberSequence(())) }
    pub const fn between(from: f64, to: f64) -> NumberSequence { luau!("NumberSequence.new($from, $to)", NumberSequence(())) }
    pub fn from_keypoints(keypoints: &[NumberSequenceKeypoint]) -> NumberSequence { luau!("NumberSequence.new($keypoints)") }
    pub fn keypoints(&self) -> Vec<NumberSequenceKeypoint> { luau!("$self.Keypoints") }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ColorSequenceKeypoint { pub time: f64, pub value: Color3 }
impl ColorSequenceKeypoint { pub fn new(time: f64, value: Color3) -> ColorSequenceKeypoint { luau!("ColorSequenceKeypoint.new($time, $value)") } }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ColorSequence(());
impl ColorSequence {
    pub const fn new(color: Color3) -> ColorSequence { luau!("ColorSequence.new($color)", ColorSequence(())) }
    pub const fn between(from: Color3, to: Color3) -> ColorSequence { luau!("ColorSequence.new($from, $to)", ColorSequence(())) }
    pub fn from_keypoints(keypoints: &[ColorSequenceKeypoint]) -> ColorSequence { luau!("ColorSequence.new($keypoints)") }
    pub fn keypoints(&self) -> Vec<ColorSequenceKeypoint> { luau!("$self.Keypoints") }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct TweenInfo(());
impl TweenInfo {
    pub const fn new(seconds: f64) -> TweenInfo { luau!("TweenInfo.new($seconds)", TweenInfo(())) }
    pub const fn with_style(seconds: f64, style: Enum::EasingStyle, direction: Enum::EasingDirection) -> TweenInfo { luau!("TweenInfo.new($seconds, $style, $direction)", TweenInfo(())) }
    /// `repeats` of -1 goes on for ever.
    pub const fn with_repeats(seconds: f64, style: Enum::EasingStyle, direction: Enum::EasingDirection, repeats: i32, reverses: bool, delay: f64) -> TweenInfo {
        luau!("TweenInfo.new($seconds, $style, $direction, $repeats, $reverses, $delay)", TweenInfo(()))
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PhysicalProperties { pub density: f64, pub friction: f64, pub elasticity: f64 }
impl PhysicalProperties {
    pub fn new(density: f64, friction: f64, elasticity: f64) -> PhysicalProperties { luau!("PhysicalProperties.new($density, $friction, $elasticity)") }
    pub fn from_material(material: Enum::Material) -> PhysicalProperties { luau!("PhysicalProperties.new($material)") }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Font(());
impl Font {
    pub fn from_enum(font: Enum::Font) -> Font { luau!("Font.fromEnum($font)") }
    pub fn from_name(name: &str, weight: Enum::FontWeight, style: Enum::FontStyle) -> Font { luau!("Font.fromName($name, $weight, $style)") }
    pub fn from_id(id: i64, weight: Enum::FontWeight, style: Enum::FontStyle) -> Font { luau!("Font.fromId($id, $weight, $style)") }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Content(());
impl Content {
    pub fn from_uri(uri: &str) -> Content { luau!("Content.fromUri($uri)") }
    pub fn from_asset_id(id: i64) -> Content { luau!("Content.fromAssetId($id)") }
    pub const fn none() -> Content { luau!("Content.none") }
    pub fn uri(&self) -> Option<String> { luau!("$self.Uri") }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Faces { pub top: bool, pub bottom: bool, pub left: bool, pub right: bool, pub back: bool, pub front: bool }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Axes { pub x: bool, pub y: bool, pub z: bool }
impl Faces { pub fn new(faces: &[Enum::NormalId]) -> Faces { luau!("Faces.new(table.unpack($faces))") } }
impl Axes { pub fn new(axes: &[Enum::Axis]) -> Axes { luau!("Axes.new(table.unpack($axes))") } }

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct DateTime { pub unix_timestamp: i64, pub unix_timestamp_millis: i64 }
impl DateTime {
    pub fn now() -> DateTime { luau!("DateTime.now()") }
    pub fn from_unix_timestamp(seconds: i64) -> DateTime { luau!("DateTime.fromUnixTimestamp($seconds)") }
    pub fn to_iso_date(&self) -> String { luau!("$self:ToIsoDate()") }
    pub fn format_universal_time(&self, format: &str, locale: &str) -> String { luau!("$self:FormatUniversalTime($format, $locale)") }
    pub fn format_local_time(&self, format: &str, locale: &str) -> String { luau!("$self:FormatLocalTime($format, $locale)") }
}

#[derive(Clone, PartialEq, Debug)]
pub struct PathWaypoint { pub position: Vector3, pub action: Enum::PathWaypointAction, pub label: String }

/// What `raycast` hit.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct RaycastResult {
    pub distance: f64,
    pub instance: BasePart,
    pub material: Enum::Material,
    pub position: Vector3,
    pub normal: Vector3,
}

/// Settings for `raycast_with`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct RaycastParams(());
impl RaycastParams {
    pub fn new() -> RaycastParams { luau!("RaycastParams.new()") }
    pub fn set_filter_type(&self, value: Enum::RaycastFilterType) { luau!("$self.FilterType = $value") }
    pub fn set_ignore_water(&self, value: bool) { luau!("$self.IgnoreWater = $value") }
}
/// Settings for `get_part_bounds_in_box_with` and the like.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct OverlapParams(());
impl OverlapParams {
    pub fn new() -> OverlapParams { luau!("OverlapParams.new()") }
    pub fn set_filter_type(&self, value: Enum::RaycastFilterType) { luau!("$self.FilterType = $value") }
    pub fn set_max_parts(&self, value: i32) { luau!("$self.MaxParts = $value") }
}
//@each T: RaycastParams OverlapParams
impl __T {
    /// What to leave out, or what to look for: see `set_filter_type`.
    pub fn set_filter(&self, instances: &[Instance]) { luau!("$self.FilterDescendantsInstances = $instances") }
    pub fn set_collision_group(&self, value: &str) { luau!("$self.CollisionGroup = $value") }
    pub fn set_respect_can_collide(&self, value: bool) { luau!("$self.RespectCanCollide = $value") }
}
//@end

/// Random numbers.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Random(());
impl Random {
    pub fn new() -> Random { luau!("Random.new()") }
    pub fn with_seed(seed: i64) -> Random { luau!("Random.new($seed)") }
    /// From `low` to `high`, both included.
    pub fn next_integer(&self, low: i32, high: i32) -> i32 { luau!("$self:NextInteger($low, $high)") }
    /// From 0 to 1.
    pub fn next_number(&self) -> f64 { luau!("$self:NextNumber()") }
    pub fn next_number_in(&self, low: f64, high: f64) -> f64 { luau!("$self:NextNumber($low, $high)") }
    pub fn next_unit_vector(&self) -> Vector3 { luau!("$self:NextUnitVector()") }
    pub fn shuffle<T>(&self, list: &mut [T]) { luau!("$self:Shuffle($list)") }
    /// One of the items, or `None` from an empty list.
    pub fn pick<'a, T>(&self, list: &'a [T]) -> Option<&'a T> {
        if list.is_empty() { None } else { Some(&list[self.next_integer(1, list.len() as i32) as usize - 1]) }
    }
}

//@each T: Vector3 Vector2 CFrame Color3 UDim UDim2 BrickColor NumberRange Rect Vector3int16
impl std::fmt::Display for __T { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { luau!("rt.pad($f, tostring($self))") } }
//@end
