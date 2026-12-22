//! Roblox's API for RattleLuau. Written by RattleLuau: don't edit it here.
//!
//! This crate only gives types. RattleLuau turns the calls into Luau, and
//! running them as native code panics.
#![allow(warnings)]

/// Luau to write in place of a call, as the whole body of a function: `$x` is the
/// parameter `x`. RattleLuau trusts the types that the function gives.
#[macro_export]
macro_rules! luau {
    ($text:literal, $value:expr) => { $value };
    ($($text:tt)*) => { panic!("this only runs in Roblox") };
}

macro_rules! class {
    ($name:ident) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        pub struct $name(());
        impl Class for $name {}
        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { luau!() }
        }
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { luau!() }
        }
    };
    ($name:ident: $up:ident) => {
        class!($name);
        impl std::ops::Deref for $name {
            type Target = $up;
            fn deref(&self) -> &$up { luau!() }
        }
    };
}

macro_rules! enumeration {
    ($name:ident { $($item:ident),* }) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        #[non_exhaustive]
        pub enum $name { $($item),* }
        impl super::EnumItem for $name {}
    };
}

/// A class of instances.
pub trait Class: Copy {}
/// What every one of Roblox's enums has.
pub trait EnumItem {
    fn name(&self) -> String { luau!() }
    fn value(&self) -> i32 { luau!() }
}
