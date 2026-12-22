// What the real crate does with macros, for RattleLuau's own checker.
use std::fmt::{Debug, Display, Formatter};
use std::hash::{Hash, __Key};

/// A class of instances.
pub trait Class {}
/// One of Roblox's enums.
pub trait __Item {}

impl<T: Class> Clone for T { fn clone(&self) -> T { luau!("$self") } }
impl<T: Class> PartialEq for T { fn eq(&self, other: &T) -> bool { luau!("$self == $other") } }
impl<T: Class> Eq for T {}
impl<T: Class> Hash for T { fn __key(&self) -> __Key { luau!("$self") } }
impl<T: Class> Debug for T { fn fmt(&self, f: &mut Formatter) -> std::fmt::Result { luau!("rt.write($f, tostring($self))") } }
impl<T: Class> Display for T { fn fmt(&self, f: &mut Formatter) -> std::fmt::Result { luau!("rt.pad($f, tostring($self))") } }

impl<T: __Item> Clone for T { fn clone(&self) -> T { luau!("$self") } }
impl<T: __Item> PartialEq for T { fn eq(&self, other: &T) -> bool { luau!("$self == $other") } }
impl<T: __Item> Eq for T {}
impl<T: __Item> Hash for T { fn __key(&self) -> __Key { luau!("$self") } }
impl<T: __Item> Debug for T { fn fmt(&self, f: &mut Formatter) -> std::fmt::Result { luau!("rt.write($f, $self.Name)") } }
impl<T: __Item> EnumItem for T {}
/// What every one of Roblox's enums has.
pub trait EnumItem {
    fn name(&self) -> String { luau!("$self.Name") }
    fn value(&self) -> i32 { luau!("$self.Value") }
}
