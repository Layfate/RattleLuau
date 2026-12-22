// RattleLuau's standard library. It is compiled like user code, and only what
// a script reaches is written to it.
//
// `luau!("..")` as a whole body is pasted at each call. In it, `$x` is an
// argument, `$x:slot` is one as a container holds it, `$fn(Trait::f, T)` is a
// function, `$simple(K)` says whether a key is its own hash key, and a leading
// `@slot` says that the result comes from a container.
// `luau!("set", new, result)` changes the place that `$self` borrows.

pub mod prelude {
    pub use crate::borrow::ToOwned;
    pub use crate::boxed::Box;
    pub use crate::clone::Clone;
    pub use crate::cmp::{Eq, Ord, PartialEq, PartialOrd};
    pub use crate::convert::{AsRef, From, Into, TryFrom, TryInto};
    pub use crate::default::Default;
    pub use crate::iter::{DoubleEndedIterator, ExactSizeIterator, Extend, FromIterator, IntoIterator, Iterator};
    pub use crate::marker::Copy;
    pub use crate::mem::drop;
    pub use crate::option::Option::{self, None, Some};
    pub use crate::result::Result::{self, Err, Ok};
    pub use crate::string::{String, ToString};
    pub use crate::vec::Vec;
}

pub mod __rt {
    use crate::hash::__Key;
    use crate::ops::__Bounds;

    pub fn println(s: String) { luau!("print($s)") }
    pub fn print(s: String) { luau!("rt.print($s)") }
    pub fn eprintln(s: String) { luau!("rt.warn($s)") }
    pub fn eprint(s: String) { luau!("rt.warn($s)") }
    pub fn panic(s: String) -> ! { luau!("rt.panic($s)") }
    pub fn name<T>(x: &T) -> &str { luau!("$x") }
    pub fn from_elem<T: Clone>(x: T, n: usize) -> Vec<T> { luau!("rt.filled($x:slot, $n, $clone(T))") }
    pub fn list_eq<T: PartialEq<U>, U>(a: &[T], b: &[U]) -> bool {
        if a.len() != b.len() {
            return false;
        }
        for i in 0..a.len() {
            if a[i] != b[i] {
                return false;
            }
        }
        true
    }
    pub fn slice<T, R: __Bounds>(v: &[T], r: R) -> &[T] { __slice(v, r.__lo(), r.__hi(v.len())) }
    pub fn __slice<T>(v: &[T], lo: usize, hi: usize) -> &[T] { luau!("rt.slice($v, $lo, $hi)") }
    pub fn str_slice<R: __Bounds>(s: &str, r: R) -> &str { __str_slice(s, r.__lo(), r.__hi(s.len())) }
    pub fn __str_slice(s: &str, lo: usize, hi: usize) -> &str { luau!("rt.str_slice($s, $lo, $hi)") }
    /// Takes the value out of a place that is about to get another.
    pub fn detach<T>(place: &mut T) -> T { luau!("$detach(place)") }

    /// A bare Luau table.
    pub struct Table<T>(T);
    impl<T> Table<T> {
        pub fn new() -> Table<T> { luau!("{}") }
        pub fn get(&self, k: &__Key) -> Option<&T> { luau!("$self[$k]") }
        pub fn raw(&self, k: &__Key) -> Option<T> { luau!("$self[$k]") }
        pub fn set(&self, k: __Key, v: T) { luau!("$self[$k] = $v:slot") }
        pub fn unset(&self, k: &__Key) { luau!("$self[$k] = nil") }
        pub fn at(&self, k: __Key) -> &mut T { luau!("$ref(self, k)") }
    }
}

pub mod marker {
    pub trait Copy: Clone {}
    // It has no `Debug`, which would have to write the type's whole path.
    pub struct PhantomData<T>;
    impl<T> Clone for PhantomData<T> { fn clone(&self) -> Self { PhantomData } }
    impl<T> Copy for PhantomData<T> {}
    impl<T> Default for PhantomData<T> { fn default() -> Self { PhantomData } }
    impl<T> PartialEq for PhantomData<T> { fn eq(&self, o: &Self) -> bool { true } }
    impl<T> Eq for PhantomData<T> {}
    impl<T> Copy for &T {}
    impl<T: Copy> Copy for Option<T> {}
    impl<T: Copy, E: Copy> Copy for Result<T, E> {}
    impl<T: Copy, const N: usize> Copy for [T; N] {}
    //@each T: i8 i16 i32 i64 isize u8 u16 u32 u64 usize f32 f64 bool char ()
    impl Copy for __T {}
    //@end
}

pub mod clone {
    pub trait Clone {
        fn clone(&self) -> Self;
    }
    impl<T> Clone for &T { fn clone(&self) -> Self { luau!("$self") } }
    impl Clone for String { fn clone(&self) -> Self { luau!("$self") } }
    impl<T> Clone for crate::rc::Rc<T> { fn clone(&self) -> Self { luau!("$self") } }
    impl<T: Clone> Clone for Box<T> { fn clone(&self) -> Self { Box::new(T::clone(&**self)) } }
    impl<T: Clone> Clone for Option<T> {
        fn clone(&self) -> Self { match self { Some(x) => Some(x.clone()), None => None } }
    }
    impl<T: Clone, E: Clone> Clone for Result<T, E> {
        fn clone(&self) -> Self { match self { Ok(x) => Ok(x.clone()), Err(e) => Err(e.clone()) } }
    }
    impl<T: Clone> Clone for Vec<T> { fn clone(&self) -> Self { luau!("rt.clone_list($self, $clone(T))") } }
    impl<T: Clone, const N: usize> Clone for [T; N] {
        fn clone(&self) -> Self { luau!("rt.clone_list($self, $clone(T))") }
    }
    //@each T: i8 i16 i32 i64 isize u8 u16 u32 u64 usize f32 f64 bool char ()
    impl Clone for __T { fn clone(&self) -> Self { luau!("$self") } }
    //@end
}

pub mod boxed {
    pub struct Box<T>(T);
    impl<T> Box<T> {
        pub fn new(x: T) -> Box<T> { luau!("$x") }
    }
}

pub mod rc {
    pub struct Rc<T>(T);
    impl<T> Rc<T> {
        pub fn new(x: T) -> Rc<T> { luau!("$x") }
        pub fn ptr_eq(a: &Rc<T>, b: &Rc<T>) -> bool { luau!("$ptr_eq(a, b, T)") }
    }
}

pub mod sync {
    pub use crate::rc::Rc as Arc;
}

pub mod cell {
    pub struct Cell<T> { value: T }
    impl<T> Cell<T> {
        pub fn new(value: T) -> Cell<T> { Cell { value } }
        pub fn set(&self, value: T) { luau!("$self.value = $value") }
        pub fn replace(&self, value: T) -> T { let old = self.__get(); self.set(value); old }
        pub fn into_inner(self) -> T { luau!("$self.value") }
        fn __get(&self) -> T { luau!("$self.value") }
    }
    impl<T: Copy> Cell<T> { pub fn get(&self) -> T { self.value } }
    impl<T: Copy> Cell<T> { pub fn update<F: FnOnce(T) -> T>(&self, f: F) { self.set(f(self.get())); } }
    impl<T> Cell<T> {
        pub fn swap(&self, o: &Cell<T>) { let mine = self.replace(o.__get()); o.set(mine); }
        pub fn get_mut(&mut self) -> &mut T { &mut self.value }
    }
    impl<T: Default> Cell<T> { pub fn take(&self) -> T { self.replace(T::default()) } }

    pub struct RefCell<T> { value: T }
    pub type Ref<T> = &T;
    pub type RefMut<T> = &mut T;
    impl<T> RefCell<T> {
        pub fn new(value: T) -> RefCell<T> { RefCell { value } }
        pub fn borrow(&self) -> &T { &self.value }
        pub fn borrow_mut(&self) -> &mut T { luau!("$field(self, value)") }
        pub fn replace(&self, value: T) -> T { crate::mem::replace(self.borrow_mut(), value) }
        pub fn replace_with<F: FnOnce(&mut T) -> T>(&self, f: F) -> T { let new = f(self.borrow_mut()); self.replace(new) }
        pub fn swap(&self, o: &RefCell<T>) { crate::mem::swap(self.borrow_mut(), o.borrow_mut()); }
        pub fn get_mut(&mut self) -> &mut T { &mut self.value }
        pub fn into_inner(self) -> T { luau!("$self.value") }
    }
    impl<T: Default> RefCell<T> { pub fn take(&self) -> T { self.replace(T::default()) } }
    impl<T: Default> Default for RefCell<T> { fn default() -> Self { RefCell::new(T::default()) } }
    impl<T: Default> Default for Cell<T> { fn default() -> Self { Cell::new(T::default()) } }
    impl<T: Copy> Clone for Cell<T> { fn clone(&self) -> Self { Cell::new(self.get()) } }
    impl<T: Clone> Clone for RefCell<T> { fn clone(&self) -> Self { RefCell::new(self.value.clone()) } }
}

pub mod mem {
    pub fn replace<T>(dest: &mut T, src: T) -> T {
        let old = crate::__rt::detach(dest);
        *dest = src;
        old
    }
    pub fn take<T: Default>(dest: &mut T) -> T { replace(dest, T::default()) }
    pub fn swap<T>(a: &mut T, b: &mut T) {
        let x = crate::__rt::detach(a);
        *a = crate::__rt::detach(b);
        *b = x;
    }
    pub fn drop<T>(x: T) { luau!("") }
}

pub mod borrow {
    pub trait ToOwned { type Owned; fn to_owned(&self) -> Self::Owned; }
    impl ToOwned for str { type Owned = String; fn to_owned(&self) -> String { luau!("$self") } }
    impl<T: Clone> ToOwned for [T] { type Owned = Vec<T>; fn to_owned(&self) -> Vec<T> { self.to_vec() } }
    impl<T: Clone> ToOwned for T { type Owned = T; fn to_owned(&self) -> T { self.clone() } }

    pub enum Cow<B: ToOwned> { Borrowed(&B), Owned(B::Owned) }
    impl<B: ToOwned> crate::ops::Deref for Cow<B> {
        type Target = B;
        fn deref(&self) -> &B { match self { Cow::Borrowed(b) => *b, Cow::Owned(o) => as_borrowed(o) } }
    }
    // A `String` and a `str` are the same in Luau, as are a `Vec` and a slice.
    fn as_borrowed<A, B>(owned: &A) -> &B { luau!("$owned") }
    impl<B: ToOwned> Cow<B> {
        pub fn into_owned(self) -> B::Owned { match self { Cow::Borrowed(b) => b.to_owned(), Cow::Owned(o) => o } }
        pub fn to_mut(&mut self) -> &mut B::Owned {
            if let Cow::Borrowed(b) = self { *self = Cow::Owned(b.to_owned()); }
            match self { Cow::Owned(o) => o, Cow::Borrowed(_) => unreachable!() }
        }
    }
    impl<B: ToOwned> AsRef<B> for Cow<B> { fn as_ref(&self) -> &B { &**self } }
    impl<B: ToOwned> Clone for Cow<B> {
        fn clone(&self) -> Self { match self { Cow::Borrowed(b) => Cow::Borrowed(*b), Cow::Owned(_) => Cow::Owned((**self).to_owned()) } }
    }
    impl<B: ToOwned + PartialEq> PartialEq for Cow<B> { fn eq(&self, o: &Self) -> bool { **self == **o } }
    impl<B: ToOwned + Eq> Eq for Cow<B> {}
    impl PartialEq<str> for Cow<str> { fn eq(&self, o: &str) -> bool { **self == *o } }
    impl PartialEq<&str> for Cow<str> { fn eq(&self, o: &&str) -> bool { **self == **o } }
    impl<B: ToOwned + crate::hash::Hash> crate::hash::Hash for Cow<B> { fn __key(&self) -> crate::hash::__Key { (**self).__key() } }
    impl<B: ToOwned + crate::fmt::Debug> crate::fmt::Debug for Cow<B> { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { (**self).fmt(f) } }
    impl<B: ToOwned + crate::fmt::Display> crate::fmt::Display for Cow<B> { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { (**self).fmt(f) } }
    impl From<&str> for Cow<str> { fn from(s: &str) -> Self { Cow::Borrowed(s) } }
    impl From<String> for Cow<str> { fn from(s: String) -> Self { Cow::Owned(s) } }
    impl From<Cow<str>> for String { fn from(s: Cow<str>) -> String { s.into_owned() } }
}

pub mod array {
    pub fn from_fn<T, const N: usize, F: FnMut(usize) -> T>(mut f: F) -> [T; N] {
        let mut all = Vec::new();
        for i in 0..N { all.push(f(i)); }
        list_as_array(all)
    }
    fn list_as_array<T, const N: usize>(all: Vec<T>) -> [T; N] { luau!("$all") }
}

pub mod default {
    pub trait Default { fn default() -> Self; }
    impl Default for char { fn default() -> Self { '\0' } }
    impl Default for bool { fn default() -> Self { false } }
    impl Default for String { fn default() -> Self { String::new() } }
    impl Default for &str { fn default() -> Self { "" } }
    impl Default for () { fn default() -> Self { () } }
    impl Default for Box<str> { fn default() -> Self { luau!("\"\"") } }
    impl<T> Default for Box<[T]> { fn default() -> Self { luau!("{}") } }
    impl<T> Default for Option<T> { fn default() -> Self { None } }
    impl<T> Default for Vec<T> { fn default() -> Self { Vec::new() } }
    impl<T: Default> Default for Box<T> { fn default() -> Self { Box::new(T::default()) } }
    impl<T: Default> Default for crate::rc::Rc<T> { fn default() -> Self { crate::rc::Rc::new(T::default()) } }
    impl<T: Default, const N: usize> Default for [T; N] {
        fn default() -> Self { luau!("rt.filled_by($N, $fn(Default::default, T))") }
    }
    //@each T: i8 i16 i32 i64 isize u8 u16 u32 u64 usize f32 f64
    impl Default for __T { fn default() -> Self { 0 as __T } }
    //@end
}

pub mod convert {
    pub trait From<T> { fn from(x: T) -> Self; }
    pub trait Into<T> { fn into(self) -> T; }
    impl<T, U: From<T>> Into<U> for T { fn into(self) -> U { U::from(self) } }
    impl<T> From<T> for T { fn from(x: T) -> T { luau!("$x") } }
    impl From<&str> for String { fn from(x: &str) -> String { luau!("$x") } }
    impl From<&String> for String { fn from(x: &String) -> String { luau!("$x") } }
    impl From<char> for String { fn from(x: char) -> String { luau!("$x") } }
    impl<T> From<T> for Option<T> { fn from(x: T) -> Option<T> { Some(x) } }
    impl From<&str> for Box<str> { fn from(s: &str) -> Box<str> { luau!("$s") } }
    impl From<String> for Box<str> { fn from(s: String) -> Box<str> { luau!("$s") } }
    impl From<Box<str>> for String { fn from(s: Box<str>) -> String { luau!("$s") } }
    impl From<&str> for crate::rc::Rc<str> { fn from(s: &str) -> crate::rc::Rc<str> { luau!("$s") } }
    impl From<String> for crate::rc::Rc<str> { fn from(s: String) -> crate::rc::Rc<str> { luau!("$s") } }
    impl<T> From<Vec<T>> for Box<[T]> { fn from(v: Vec<T>) -> Box<[T]> { luau!("$v") } }
    impl<T> From<Vec<T>> for crate::rc::Rc<[T]> { fn from(v: Vec<T>) -> crate::rc::Rc<[T]> { luau!("$v") } }
    impl<T> From<Box<[T]>> for Vec<T> { fn from(v: Box<[T]>) -> Vec<T> { luau!("$v") } }
    impl<T> From<T> for crate::rc::Rc<T> { fn from(x: T) -> crate::rc::Rc<T> { luau!("$x") } }
    impl<T> From<T> for crate::cell::Cell<T> { fn from(x: T) -> crate::cell::Cell<T> { crate::cell::Cell::new(x) } }
    impl<T> From<T> for crate::cell::RefCell<T> { fn from(x: T) -> crate::cell::RefCell<T> { crate::cell::RefCell::new(x) } }
    impl<T> From<T> for Box<T> { fn from(x: T) -> Box<T> { luau!("$x") } }
    impl<T, const N: usize> From<[T; N]> for Vec<T> { fn from(x: [T; N]) -> Vec<T> { luau!("$x") } }
    impl<T: Clone> From<&[T]> for Vec<T> { fn from(x: &[T]) -> Vec<T> { x.to_vec() } }
    impl From<bool> for i32 { fn from(x: bool) -> i32 { x as i32 } }
    impl From<bool> for u32 { fn from(x: bool) -> u32 { x as u32 } }
    impl From<char> for u32 { fn from(x: char) -> u32 { x as u32 } }
    impl From<u8> for char { fn from(x: u8) -> char { x as char } }
    //@each T: u16 u32 u64 usize i16 i32 i64 isize f32 f64
    impl From<u8> for __T { fn from(x: u8) -> __T { luau!("$x") } }
    //@end
    //@each T: u32 u64 usize i32 i64 f32 f64
    impl From<u16> for __T { fn from(x: u16) -> __T { luau!("$x") } }
    //@end
    //@each T: u64 i64 f64
    impl From<u32> for __T { fn from(x: u32) -> __T { luau!("$x") } }
    //@end
    //@each T: i16 i32 i64 isize f32 f64
    impl From<i8> for __T { fn from(x: i8) -> __T { luau!("$x") } }
    //@end
    //@each T: i32 i64 isize f32 f64
    impl From<i16> for __T { fn from(x: i16) -> __T { luau!("$x") } }
    //@end
    impl From<i32> for i64 { fn from(x: i32) -> i64 { luau!("$x") } }
    impl From<i32> for f64 { fn from(x: i32) -> f64 { luau!("$x") } }
    impl From<f32> for f64 { fn from(x: f32) -> f64 { luau!("$x") } }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Infallible {}

    pub trait AsRef<T> { fn as_ref(&self) -> &T; }
    impl AsRef<str> for str { fn as_ref(&self) -> &str { luau!("$self") } }
    impl AsRef<str> for String { fn as_ref(&self) -> &str { luau!("$self") } }
    impl<T: AsRef<U>, U> AsRef<U> for &T { fn as_ref(&self) -> &U { T::as_ref(*self) } }

    pub trait TryFrom<T> { type Error; fn try_from(x: T) -> Result<Self, Self::Error>; }
    pub trait TryInto<T> { type Error; fn try_into(self) -> Result<T, Self::Error>; }
    impl<T, U: TryFrom<T>> TryInto<U> for T {
        type Error = U::Error;
        fn try_into(self) -> Result<U, U::Error> { U::try_from(self) }
    }
    use crate::num::{__Int, TryFromIntError};
    //@each T: i8 i16 i32 i64 isize u8 u16 u32 u64 usize
    impl<A: __Int> TryFrom<A> for __T {
        type Error = TryFromIntError;
        fn try_from(x: A) -> Result<__T, TryFromIntError> {
            let n = x.__as_f64();
            if n > __T::__HI { return Err(TryFromIntError(crate::num::IntErrorKind::PosOverflow)); }
            if n < __T::__LO { return Err(TryFromIntError(crate::num::IntErrorKind::NegOverflow)); }
            Ok(n as __T)
        }
    }
    //@end
}

pub mod cmp {
    pub enum Ordering { Less = -1, Equal = 0, Greater = 1 }
    use Ordering::*;
    impl Clone for Ordering { fn clone(&self) -> Self { luau!("$self") } }
    impl Copy for Ordering {}
    impl PartialEq for Ordering { fn eq(&self, o: &Ordering) -> bool { luau!("$self == $o") } }
    impl Eq for Ordering {}
    impl crate::fmt::Debug for Ordering {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { f.write_str(crate::__rt::name(self)) }
    }
    impl Ordering {
        pub fn reverse(self) -> Ordering { match self { Less => Greater, Equal => Equal, Greater => Less } }
        pub fn then(self, o: Ordering) -> Ordering { if self == Equal { o } else { self } }
        pub fn then_with<F: FnOnce() -> Ordering>(self, f: F) -> Ordering { if self == Equal { f() } else { self } }
        pub fn is_eq(self) -> bool { self == Equal }
        pub fn is_ne(self) -> bool { self != Equal }
        pub fn is_lt(self) -> bool { self == Less }
        pub fn is_gt(self) -> bool { self == Greater }
        pub fn is_le(self) -> bool { self != Greater }
        pub fn is_ge(self) -> bool { self != Less }
    }

    pub trait PartialEq<Rhs = Self> {
        fn eq(&self, other: &Rhs) -> bool;
        fn ne(&self, other: &Rhs) -> bool { !self.eq(other) }
    }
    pub trait Eq: PartialEq {}
    pub trait PartialOrd<Rhs = Self>: PartialEq<Rhs> {
        fn partial_cmp(&self, other: &Rhs) -> Option<Ordering>;
        fn lt(&self, other: &Rhs) -> bool { matches!(self.partial_cmp(other), Some(Less)) }
        fn le(&self, other: &Rhs) -> bool { matches!(self.partial_cmp(other), Some(Less | Equal)) }
        fn gt(&self, other: &Rhs) -> bool { matches!(self.partial_cmp(other), Some(Greater)) }
        fn ge(&self, other: &Rhs) -> bool { matches!(self.partial_cmp(other), Some(Greater | Equal)) }
    }
    pub trait Ord: Eq + PartialOrd {
        fn cmp(&self, other: &Self) -> Ordering;
        fn max(self, other: Self) -> Self { if other.cmp(&self) == Less { self } else { other } }
        fn min(self, other: Self) -> Self { if other.cmp(&self) == Less { other } else { self } }
        fn clamp(self, lo: Self, hi: Self) -> Self {
            assert!(lo.cmp(&hi) != Greater, "assertion failed: min <= max");
            if self.cmp(&lo) == Less { lo } else if self.cmp(&hi) == Greater { hi } else { self }
        }
    }
    pub fn max<T: Ord>(a: T, b: T) -> T { a.max(b) }
    pub fn min<T: Ord>(a: T, b: T) -> T { a.min(b) }

    pub struct Reverse<T>(pub T);
    impl<T: Clone> Clone for Reverse<T> { fn clone(&self) -> Self { Reverse(self.0.clone()) } }
    impl<T: Copy> Copy for Reverse<T> {}
    impl<T: PartialEq> PartialEq for Reverse<T> { fn eq(&self, o: &Self) -> bool { self.0 == o.0 } }
    impl<T: Eq> Eq for Reverse<T> {}
    impl<T: PartialOrd> PartialOrd for Reverse<T> {
        fn partial_cmp(&self, o: &Self) -> Option<Ordering> { o.0.partial_cmp(&self.0) }
    }
    impl<T: Ord> Ord for Reverse<T> { fn cmp(&self, o: &Self) -> Ordering { o.0.cmp(&self.0) } }

    //@each T: i8 i16 i32 i64 isize u8 u16 u32 u64 usize char bool f32 f64 str String
    impl PartialEq for __T { fn eq(&self, o: &__T) -> bool { luau!("$self == $o") } }
    //@end
    //@each T: i8 i16 i32 i64 isize u8 u16 u32 u64 usize char bool str String ()
    impl Eq for __T {}
    //@end
    //@each T: i8 i16 i32 i64 isize u8 u16 u32 u64 usize char str String
    impl PartialOrd for __T {
        fn partial_cmp(&self, o: &__T) -> Option<Ordering> { luau!("rt.cmp($self, $o)") }
        fn lt(&self, o: &__T) -> bool { luau!("$self < $o") }
        fn le(&self, o: &__T) -> bool { luau!("$self <= $o") }
        fn gt(&self, o: &__T) -> bool { luau!("$self > $o") }
        fn ge(&self, o: &__T) -> bool { luau!("$self >= $o") }
    }
    impl Ord for __T { fn cmp(&self, o: &__T) -> Ordering { luau!("rt.cmp($self, $o)") } }
    //@end
    //@each T: f32 f64
    impl PartialOrd for __T {
        fn partial_cmp(&self, o: &__T) -> Option<Ordering> { luau!("rt.cmp($self, $o)") }
        fn lt(&self, o: &__T) -> bool { luau!("$self < $o") }
        fn le(&self, o: &__T) -> bool { luau!("$self <= $o") }
        fn gt(&self, o: &__T) -> bool { luau!("$self > $o") }
        fn ge(&self, o: &__T) -> bool { luau!("$self >= $o") }
    }
    //@end
    impl PartialEq for () { fn eq(&self, o: &()) -> bool { true } }
    impl PartialOrd for () { fn partial_cmp(&self, o: &()) -> Option<Ordering> { Some(Equal) } }
    impl Ord for () { fn cmp(&self, o: &()) -> Ordering { Equal } }
    impl PartialOrd for bool {
        fn partial_cmp(&self, o: &bool) -> Option<Ordering> { Some((*self as i32).cmp(&(*o as i32))) }
    }
    impl Ord for bool { fn cmp(&self, o: &bool) -> Ordering { (*self as i32).cmp(&(*o as i32)) } }

    impl<T: PartialEq<U>, U> PartialEq<&U> for &T { fn eq(&self, o: &&U) -> bool { **self == **o } }
    impl<T: Eq> Eq for &T {}
    impl<T: PartialOrd<U>, U> PartialOrd<&U> for &T {
        fn partial_cmp(&self, o: &&U) -> Option<Ordering> { T::partial_cmp(*self, *o) }
    }
    impl<T: Ord> Ord for &T { fn cmp(&self, o: &&T) -> Ordering { T::cmp(*self, *o) } }
    impl<T: PartialEq<U>, U> PartialEq<&mut U> for &mut T { fn eq(&self, o: &&mut U) -> bool { **self == **o } }
    impl<T: Eq> Eq for &mut T {}
    impl<T: PartialOrd<U>, U> PartialOrd<&mut U> for &mut T {
        fn partial_cmp(&self, o: &&mut U) -> Option<Ordering> { T::partial_cmp(&**self, &**o) }
    }
    impl<T: Ord> Ord for &mut T { fn cmp(&self, o: &&mut T) -> Ordering { T::cmp(&**self, &**o) } }

    impl<T: PartialEq> PartialEq for Option<T> {
        fn eq(&self, o: &Option<T>) -> bool {
            match (self, o) { (Some(a), Some(b)) => *a == *b, (None, None) => true, _ => false }
        }
    }
    impl<T: Eq> Eq for Option<T> {}
    impl<T: PartialOrd> PartialOrd for Option<T> {
        fn partial_cmp(&self, o: &Option<T>) -> Option<Ordering> {
            match (self, o) {
                (Some(a), Some(b)) => a.partial_cmp(b),
                (None, None) => Some(Equal),
                (None, _) => Some(Less),
                _ => Some(Greater),
            }
        }
    }
    impl<T: Ord> Ord for Option<T> {
        fn cmp(&self, o: &Option<T>) -> Ordering {
            match (self, o) {
                (Some(a), Some(b)) => a.cmp(b),
                (None, None) => Equal,
                (None, _) => Less,
                _ => Greater,
            }
        }
    }
    impl<T: PartialEq, E: PartialEq> PartialEq for Result<T, E> {
        fn eq(&self, o: &Result<T, E>) -> bool {
            match (self, o) { (Ok(a), Ok(b)) => *a == *b, (Err(a), Err(b)) => *a == *b, _ => false }
        }
    }
    impl<T: Eq, E: Eq> Eq for Result<T, E> {}
    impl<T: PartialEq> PartialEq for Box<T> { fn eq(&self, o: &Box<T>) -> bool { **self == **o } }
    impl<T: Eq> Eq for Box<T> {}
    impl<T: PartialOrd> PartialOrd for Box<T> {
        fn partial_cmp(&self, o: &Box<T>) -> Option<Ordering> { T::partial_cmp(&**self, &**o) }
    }
    impl<T: Ord> Ord for Box<T> { fn cmp(&self, o: &Box<T>) -> Ordering { T::cmp(&**self, &**o) } }
    impl<T: PartialOrd> PartialOrd for crate::rc::Rc<T> {
        fn partial_cmp(&self, o: &crate::rc::Rc<T>) -> Option<Ordering> { T::partial_cmp(&**self, &**o) }
    }
    impl<T: Ord> Ord for crate::rc::Rc<T> { fn cmp(&self, o: &crate::rc::Rc<T>) -> Ordering { T::cmp(&**self, &**o) } }
    impl<T: PartialEq> PartialEq for crate::rc::Rc<T> { fn eq(&self, o: &crate::rc::Rc<T>) -> bool { **self == **o } }
    impl<T: Eq> Eq for crate::rc::Rc<T> {}
    impl<T: PartialEq> PartialEq for crate::cell::RefCell<T> {
        fn eq(&self, o: &crate::cell::RefCell<T>) -> bool { *self.borrow() == *o.borrow() }
    }
    impl<T: Copy + PartialEq> PartialEq for crate::cell::Cell<T> {
        fn eq(&self, o: &crate::cell::Cell<T>) -> bool { self.get() == o.get() }
    }

    impl<T: PartialEq> PartialEq for Vec<T> { fn eq(&self, o: &Vec<T>) -> bool { crate::__rt::list_eq(self, o) } }
    impl<T: Eq> Eq for Vec<T> {}
    impl<T: PartialEq> PartialEq for [T] { fn eq(&self, o: &[T]) -> bool { crate::__rt::list_eq(self, o) } }
    impl<T: Eq> Eq for [T] {}
    impl<T: PartialEq, const N: usize> PartialEq for [T; N] {
        fn eq(&self, o: &[T; N]) -> bool { crate::__rt::list_eq(self, o) }
    }
    impl<T: Eq, const N: usize> Eq for [T; N] {}
    fn list_partial_cmp<T: PartialOrd>(a: &[T], b: &[T]) -> Option<Ordering> {
        for i in 0..min(a.len(), b.len()) {
            let o = a[i].partial_cmp(&b[i]);
            if o != Some(Equal) { return o; }
        }
        a.len().partial_cmp(&b.len())
    }
    fn list_cmp<T: Ord>(a: &[T], b: &[T]) -> Ordering {
        for i in 0..min(a.len(), b.len()) {
            let o = a[i].cmp(&b[i]);
            if o != Equal { return o; }
        }
        a.len().cmp(&b.len())
    }
    impl<T: PartialOrd> PartialOrd for Vec<T> {
        fn partial_cmp(&self, o: &Vec<T>) -> Option<Ordering> { list_partial_cmp(self, o) }
    }
    impl<T: Ord> Ord for Vec<T> { fn cmp(&self, o: &Vec<T>) -> Ordering { list_cmp(self, o) } }
    impl<T: PartialOrd> PartialOrd for [T] {
        fn partial_cmp(&self, o: &[T]) -> Option<Ordering> { list_partial_cmp(self, o) }
    }
    impl<T: Ord> Ord for [T] { fn cmp(&self, o: &[T]) -> Ordering { list_cmp(self, o) } }
    impl<T: PartialOrd, const N: usize> PartialOrd for [T; N] {
        fn partial_cmp(&self, o: &[T; N]) -> Option<Ordering> { list_partial_cmp(self, o) }
    }
    impl<T: Ord, const N: usize> Ord for [T; N] { fn cmp(&self, o: &[T; N]) -> Ordering { list_cmp(self, o) } }
}

pub mod hash {
    /// What a Luau table can use as a key for a value.
    pub struct __Key;
    pub trait Hash { fn __key(&self) -> __Key; }
    pub fn __join(keys: &[__Key]) -> __Key { luau!("rt.join_keys($keys)") }
    impl<T: Hash> Hash for &T { fn __key(&self) -> __Key { T::__key(*self) } }
    impl<T: Hash> Hash for Box<T> { fn __key(&self) -> __Key { T::__key(&**self) } }
    impl<T: Hash> Hash for crate::rc::Rc<T> { fn __key(&self) -> __Key { T::__key(&**self) } }
    impl<T: Hash> Hash for Option<T> {
        fn __key(&self) -> __Key {
            match self { Some(x) => __join(&[1usize.__key(), x.__key()]), None => __join(&[0usize.__key()]) }
        }
    }
    fn list_key<T: Hash>(v: &[T]) -> __Key {
        let mut keys = Vec::new();
        for x in v { keys.push(x.__key()); }
        __join(&keys)
    }
    impl<T: Hash> Hash for Vec<T> { fn __key(&self) -> __Key { list_key(self) } }
    impl<T: Hash> Hash for [T] { fn __key(&self) -> __Key { list_key(self) } }
    impl<T: Hash, const N: usize> Hash for [T; N] { fn __key(&self) -> __Key { list_key(self) } }
    impl Hash for () { fn __key(&self) -> __Key { __join(&[]) } }
    //@each T: i8 i16 i32 i64 isize u8 u16 u32 u64 usize char bool str String
    impl Hash for __T { fn __key(&self) -> __Key { luau!("$self") } }
    //@end
}

pub mod ops {
    pub trait Deref { type Target; fn deref(&self) -> &Self::Target; }
    pub trait DerefMut: Deref { fn deref_mut(&mut self) -> &mut Self::Target; }
    pub trait Index<I> { type Output; fn index(&self, i: I) -> &Self::Output; }
    pub trait IndexMut<I>: Index<I> { fn index_mut(&mut self, i: I) -> &mut Self::Output; }
    pub trait Neg { type Output; fn neg(self) -> Self::Output; }
    pub trait Not { type Output; fn not(self) -> Self::Output; }
    pub trait Add<Rhs = Self> { type Output; fn add(self, o: Rhs) -> Self::Output; }
    pub trait Sub<Rhs = Self> { type Output; fn sub(self, o: Rhs) -> Self::Output; }
    pub trait Mul<Rhs = Self> { type Output; fn mul(self, o: Rhs) -> Self::Output; }
    pub trait Div<Rhs = Self> { type Output; fn div(self, o: Rhs) -> Self::Output; }
    pub trait Rem<Rhs = Self> { type Output; fn rem(self, o: Rhs) -> Self::Output; }
    pub trait BitAnd<Rhs = Self> { type Output; fn bitand(self, o: Rhs) -> Self::Output; }
    pub trait BitOr<Rhs = Self> { type Output; fn bitor(self, o: Rhs) -> Self::Output; }
    pub trait BitXor<Rhs = Self> { type Output; fn bitxor(self, o: Rhs) -> Self::Output; }
    pub trait Shl<Rhs = Self> { type Output; fn shl(self, o: Rhs) -> Self::Output; }
    pub trait Shr<Rhs = Self> { type Output; fn shr(self, o: Rhs) -> Self::Output; }
    pub trait AddAssign<Rhs = Self> { fn add_assign(&mut self, o: Rhs); }
    pub trait SubAssign<Rhs = Self> { fn sub_assign(&mut self, o: Rhs); }
    pub trait MulAssign<Rhs = Self> { fn mul_assign(&mut self, o: Rhs); }
    pub trait DivAssign<Rhs = Self> { fn div_assign(&mut self, o: Rhs); }
    pub trait RemAssign<Rhs = Self> { fn rem_assign(&mut self, o: Rhs); }
    pub trait BitAndAssign<Rhs = Self> { fn bitand_assign(&mut self, o: Rhs); }
    pub trait BitOrAssign<Rhs = Self> { fn bitor_assign(&mut self, o: Rhs); }
    pub trait BitXorAssign<Rhs = Self> { fn bitxor_assign(&mut self, o: Rhs); }
    pub trait ShlAssign<Rhs = Self> { fn shl_assign(&mut self, o: Rhs); }
    pub trait ShrAssign<Rhs = Self> { fn shr_assign(&mut self, o: Rhs); }

    impl Add<&str> for String { type Output = String; fn add(self, o: &str) -> String { luau!("$self .. $o") } }
    //@each T: i8 i16 i32 i64 isize u8 u16 u32 u64 usize f32 f64
    impl Add for __T { type Output = __T; fn add(self, o: __T) -> __T { self + o } }
    impl Sub for __T { type Output = __T; fn sub(self, o: __T) -> __T { self - o } }
    impl Mul for __T { type Output = __T; fn mul(self, o: __T) -> __T { self * o } }
    impl Div for __T { type Output = __T; fn div(self, o: __T) -> __T { self / o } }
    impl Rem for __T { type Output = __T; fn rem(self, o: __T) -> __T { self % o } }
    impl AddAssign for __T { fn add_assign(&mut self, o: __T) { *self += o; } }
    impl SubAssign for __T { fn sub_assign(&mut self, o: __T) { *self -= o; } }
    impl MulAssign for __T { fn mul_assign(&mut self, o: __T) { *self *= o; } }
    impl DivAssign for __T { fn div_assign(&mut self, o: __T) { *self /= o; } }
    impl RemAssign for __T { fn rem_assign(&mut self, o: __T) { *self %= o; } }
    //@end
    //@each T: i8 i16 i32 i64 isize u8 u16 u32 u64 usize bool
    impl BitAnd for __T { type Output = __T; fn bitand(self, o: __T) -> __T { self & o } }
    impl BitOr for __T { type Output = __T; fn bitor(self, o: __T) -> __T { self | o } }
    impl BitXor for __T { type Output = __T; fn bitxor(self, o: __T) -> __T { self ^ o } }
    impl BitAndAssign for __T { fn bitand_assign(&mut self, o: __T) { *self &= o; } }
    impl BitOrAssign for __T { fn bitor_assign(&mut self, o: __T) { *self |= o; } }
    impl BitXorAssign for __T { fn bitxor_assign(&mut self, o: __T) { *self ^= o; } }
    //@end
    //@each T: i8 i16 i32 i64 isize u8 u16 u32 bool
    impl Not for __T { type Output = __T; fn not(self) -> __T { !self } }
    //@end
    //@each T: i8 i16 i32 i64 isize u8 u16 u32 u64 usize
    impl<N: crate::num::__Int> Shl<N> for __T { type Output = __T; fn shl(self, n: N) -> __T { let n = n.__as_f64() as i32; self << n } }
    impl<N: crate::num::__Int> Shr<N> for __T { type Output = __T; fn shr(self, n: N) -> __T { let n = n.__as_f64() as i32; self >> n } }
    impl<N: crate::num::__Int> ShlAssign<N> for __T { fn shl_assign(&mut self, n: N) { let n = n.__as_f64() as i32; *self <<= n; } }
    impl<N: crate::num::__Int> ShrAssign<N> for __T { fn shr_assign(&mut self, n: N) { let n = n.__as_f64() as i32; *self >>= n; } }
    //@end
    impl Deref for String { type Target = str; fn deref(&self) -> &str { luau!("$self") } }
    impl<T> Deref for Vec<T> { type Target = [T]; fn deref(&self) -> &[T] { luau!("$self") } }
    impl<T> Deref for Box<T> { type Target = T; fn deref(&self) -> &T { luau!("$self") } }
    impl<T> DerefMut for Box<T> { fn deref_mut(&mut self) -> &mut T { &mut **self } }
    impl<T> DerefMut for Vec<T> { fn deref_mut(&mut self) -> &mut [T] { self.as_mut_slice() } }
    impl<T> Deref for crate::rc::Rc<T> { type Target = T; fn deref(&self) -> &T { luau!("$self") } }
    /// What `?` and `try_fold` can take apart.
    pub trait __Try { type Output; fn __branch(self) -> Result<Self::Output, Self>; fn __from(x: Self::Output) -> Self; }
    impl<T> __Try for Option<T> {
        type Output = T;
        fn __branch(self) -> Result<T, Option<T>> { match self { Some(x) => Ok(x), None => Err(None) } }
        fn __from(x: T) -> Option<T> { Some(x) }
    }
    impl<T, E> __Try for Result<T, E> {
        type Output = T;
        fn __branch(self) -> Result<T, Result<T, E>> { match self { Ok(x) => Ok(x), Err(e) => Err(Err(e)) } }
        fn __from(x: T) -> Result<T, E> { Ok(x) }
    }
    //@each T: i8 i16 i32 i64 isize f32 f64
    impl Neg for __T { type Output = __T; fn neg(self) -> __T { -self } }
    //@end

    pub struct Range<T> { pub start: T, pub end: T }
    pub struct RangeInclusive<T> { start: T, end: T }
    pub struct RangeFrom<T> { pub start: T }
    pub struct RangeTo<T> { pub end: T }
    pub struct RangeToInclusive<T> { pub end: T }
    pub struct RangeFull;
    impl<T: PartialOrd> Range<T> {
        pub fn contains(&self, x: &T) -> bool { *x >= self.start && *x < self.end }
        pub fn is_empty(&self) -> bool { !(self.start < self.end) }
    }
    impl<T: PartialOrd> RangeInclusive<T> {
        pub fn contains(&self, x: &T) -> bool { *x >= self.start && *x <= self.end }
        pub fn is_empty(&self) -> bool { !(self.start <= self.end) }
    }
    impl<T> RangeInclusive<T> {
        pub fn start(&self) -> &T { &self.start }
        pub fn end(&self) -> &T { &self.end }
    }
    impl<T: Clone> Clone for Range<T> {
        fn clone(&self) -> Self { Range { start: self.start.clone(), end: self.end.clone() } }
    }
    impl<T: Clone> Clone for RangeInclusive<T> {
        fn clone(&self) -> Self { RangeInclusive { start: self.start.clone(), end: self.end.clone() } }
    }
    impl<T: PartialEq> PartialEq for Range<T> {
        fn eq(&self, o: &Self) -> bool { self.start == o.start && self.end == o.end }
    }
    impl<T: crate::fmt::Debug> crate::fmt::Debug for Range<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            self.start.fmt(f)?;
            f.write_str("..")?;
            self.end.fmt(f)
        }
    }
    impl<T: crate::fmt::Debug> crate::fmt::Debug for RangeInclusive<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            self.start.fmt(f)?;
            f.write_str("..=")?;
            self.end.fmt(f)
        }
    }
    use crate::fmt::Debug;

    pub trait __Bounds { fn __lo(&self) -> usize; fn __hi(&self, len: usize) -> usize; }
    impl __Bounds for Range<usize> { fn __lo(&self) -> usize { self.start } fn __hi(&self, len: usize) -> usize { self.end } }
    impl __Bounds for RangeInclusive<usize> {
        fn __lo(&self) -> usize { self.start }
        fn __hi(&self, len: usize) -> usize { self.end + 1 }
    }
    impl __Bounds for RangeFrom<usize> { fn __lo(&self) -> usize { self.start } fn __hi(&self, len: usize) -> usize { len } }
    impl __Bounds for RangeTo<usize> { fn __lo(&self) -> usize { 0 } fn __hi(&self, len: usize) -> usize { self.end } }
    impl __Bounds for RangeToInclusive<usize> {
        fn __lo(&self) -> usize { 0 }
        fn __hi(&self, len: usize) -> usize { self.end + 1 }
    }
    impl __Bounds for RangeFull { fn __lo(&self) -> usize { 0 } fn __hi(&self, len: usize) -> usize { len } }

    pub enum ControlFlow<B, C = ()> { Continue(C), Break(B) }
}

pub mod option {
    pub enum Option<T> { None, Some(T) }
    impl<T> Option<T> {
        pub fn is_some(&self) -> bool { luau!("$self ~= nil") }
        pub fn is_none(&self) -> bool { luau!("$self == nil") }
        pub fn is_some_and<F: FnOnce(T) -> bool>(self, f: F) -> bool { match self { Some(x) => f(x), None => false } }
        pub fn is_none_or<F: FnOnce(T) -> bool>(self, f: F) -> bool { match self { Some(x) => f(x), None => true } }
        pub fn unwrap(self) -> T { luau!("@slot rt.unwrap($self)") }
        pub fn expect(self, msg: &str) -> T { luau!("@slot rt.expect($self, $msg)") }
        pub fn unwrap_or(self, d: T) -> T { match self { Some(x) => x, None => d } }
        pub fn unwrap_or_else<F: FnOnce() -> T>(self, f: F) -> T { match self { Some(x) => x, None => f() } }
        pub fn map<U, F: FnOnce(T) -> U>(self, f: F) -> Option<U> { match self { Some(x) => Some(f(x)), None => None } }
        pub fn map_or<U, F: FnOnce(T) -> U>(self, d: U, f: F) -> U { match self { Some(x) => f(x), None => d } }
        pub fn map_or_else<U, D: FnOnce() -> U, F: FnOnce(T) -> U>(self, d: D, f: F) -> U {
            match self { Some(x) => f(x), None => d() }
        }
        pub fn inspect<F: FnOnce(&T)>(self, f: F) -> Option<T> { if let Some(x) = &self { f(x); } self }
        pub fn and<U>(self, o: Option<U>) -> Option<U> { match self { Some(_) => o, None => None } }
        pub fn and_then<U, F: FnOnce(T) -> Option<U>>(self, f: F) -> Option<U> { match self { Some(x) => f(x), None => None } }
        pub fn or(self, o: Option<T>) -> Option<T> { match self { Some(x) => Some(x), None => o } }
        pub fn or_else<F: FnOnce() -> Option<T>>(self, f: F) -> Option<T> { match self { Some(x) => Some(x), None => f() } }
        pub fn xor(self, o: Option<T>) -> Option<T> {
            match (self, o) { (Some(a), None) => Some(a), (None, Some(b)) => Some(b), _ => None }
        }
        pub fn filter<F: FnOnce(&T) -> bool>(self, f: F) -> Option<T> {
            if let Some(x) = self { if f(&x) { return Some(x); } }
            None
        }
        pub fn ok_or<E>(self, e: E) -> Result<T, E> { match self { Some(x) => Ok(x), None => Err(e) } }
        pub fn ok_or_else<E, F: FnOnce() -> E>(self, f: F) -> Result<T, E> { match self { Some(x) => Ok(x), None => Err(f()) } }
        pub fn zip<U>(self, o: Option<U>) -> Option<(T, U)> { match (self, o) { (Some(a), Some(b)) => Some((a, b)), _ => None } }
        pub fn as_ref(&self) -> Option<&T> { luau!("$self") }
        pub fn as_mut(&mut self) -> Option<&mut T> { match self { Some(x) => Some(x), None => None } }
        pub fn take(&mut self) -> Option<T> { luau!("set", "nil", "$self") }
        pub fn replace(&mut self, x: T) -> Option<T> { luau!("set", "$x:slot", "$self") }
        pub fn insert(&mut self, x: T) -> &mut T { *self = Some(x); self.as_mut().unwrap() }
        pub fn get_or_insert(&mut self, x: T) -> &mut T {
            if self.is_none() { *self = Some(x); }
            self.as_mut().unwrap()
        }
        pub fn get_or_insert_with<F: FnOnce() -> T>(&mut self, f: F) -> &mut T {
            if self.is_none() { *self = Some(f()); }
            self.as_mut().unwrap()
        }
        pub fn iter(&self) -> crate::iter::Iter<&T> { luau!("rt.once($self)") }
    }
    impl<T> Option<T> {
        pub fn iter_mut(&mut self) -> crate::iter::Iter<&mut T> { self.as_mut().into_iter() }
    }
    impl<T: Default> Option<T> {
        pub fn unwrap_or_default(self) -> T { match self { Some(x) => x, None => T::default() } }
    }
    impl<T: crate::ops::Deref> Option<T> {
        pub fn as_deref(&self) -> Option<&T::Target> { match self { Some(x) => Some(x.deref()), None => None } }
        pub fn as_deref_mut(&mut self) -> Option<&mut T::Target> where T: crate::ops::DerefMut { match self { Some(x) => Some(x.deref_mut()), None => None } }
    }
    use crate::ops::Deref;
    impl<T: Clone> Option<&T> {
        pub fn cloned(self) -> Option<T> { match self { Some(x) => Some(x.clone()), None => None } }
        pub fn copied(self) -> Option<T> { match self { Some(x) => Some(x.clone()), None => None } }
    }
    impl<T: Clone> Option<&mut T> {
        pub fn cloned(self) -> Option<T> { match self { Some(x) => Some(T::clone(x)), None => None } }
    }
    impl<T: Copy> Option<&mut T> {
        pub fn copied(self) -> Option<T> { match self { Some(x) => Some(*x), None => None } }
    }
    impl<T> Option<T> {
        pub fn take_if<F: FnOnce(&mut T) -> bool>(&mut self, f: F) -> Option<T> {
            let yes = match self { Some(x) => f(x), None => false };
            if yes { self.take() } else { None }
        }
    }
    impl<A, B> Option<(A, B)> { pub fn unzip(self) -> (Option<A>, Option<B>) { match self { Some((a, b)) => (Some(a), Some(b)), None => (None, None) } } }
    impl<T> Option<Option<T>> { pub fn flatten(self) -> Option<T> { match self { Some(x) => x, None => None } } }
    impl<T, E> Option<Result<T, E>> {
        pub fn transpose(self) -> Result<Option<T>, E> {
            match self { Some(Ok(x)) => Ok(Some(x)), Some(Err(e)) => Err(e), None => Ok(None) }
        }
    }
    impl<T> IntoIterator for Option<T> {
        type Item = T;
        type IntoIter = crate::iter::Iter<T>;
        fn into_iter(self) -> crate::iter::Iter<T> { luau!("rt.once($self)") }
    }
    impl<T> IntoIterator for &Option<T> {
        type Item = &T;
        type IntoIter = crate::iter::Iter<&T>;
        fn into_iter(self) -> crate::iter::Iter<&T> { self.as_ref().into_iter() }
    }
    impl<T> IntoIterator for &mut Option<T> {
        type Item = &mut T;
        type IntoIter = crate::iter::Iter<&mut T>;
        fn into_iter(self) -> crate::iter::Iter<&mut T> { self.as_mut().into_iter() }
    }
    impl<T, E> IntoIterator for Result<T, E> {
        type Item = T;
        type IntoIter = crate::iter::Iter<T>;
        fn into_iter(self) -> crate::iter::Iter<T> { self.ok().into_iter() }
    }
}

pub mod result {
    use crate::fmt::Debug;
    pub enum Result<T, E> { Ok(T), Err(E) }
    impl<T, E> Result<Option<T>, E> {
        pub fn transpose(self) -> Option<Result<T, E>> { match self { Ok(Some(x)) => Some(Ok(x)), Ok(None) => None, Err(e) => Some(Err(e)) } }
    }
    impl<T: Clone, E> Result<&T, E> {
        pub fn cloned(self) -> Result<T, E> { match self { Ok(x) => Ok(x.clone()), Err(e) => Err(e) } }
        pub fn copied(self) -> Result<T, E> { match self { Ok(x) => Ok(x.clone()), Err(e) => Err(e) } }
    }
    impl<T, E> Result<T, E> {
        pub fn iter(&self) -> crate::iter::Iter<&T> { self.as_ref().ok().into_iter() }
        pub fn map_or_else<U, D: FnOnce(E) -> U, F: FnOnce(T) -> U>(self, d: D, f: F) -> U { match self { Ok(x) => f(x), Err(e) => d(e) } }
        pub fn and<U>(self, o: Result<U, E>) -> Result<U, E> { match self { Ok(_) => o, Err(e) => Err(e) } }
        pub fn or<F>(self, o: Result<T, F>) -> Result<T, F> { match self { Ok(x) => Ok(x), Err(_) => o } }
        pub fn inspect<F: FnOnce(&T)>(self, f: F) -> Result<T, E> { if let Ok(x) = &self { f(x); } self }
        pub fn inspect_err<F: FnOnce(&E)>(self, f: F) -> Result<T, E> { if let Err(e) = &self { f(e); } self }
        pub fn is_ok(&self) -> bool { luau!("$self.tag == \"Ok\"") }
        pub fn is_err(&self) -> bool { luau!("$self.tag == \"Err\"") }
        pub fn is_ok_and<F: FnOnce(T) -> bool>(self, f: F) -> bool { match self { Ok(x) => f(x), Err(_) => false } }
        pub fn is_err_and<F: FnOnce(E) -> bool>(self, f: F) -> bool { match self { Ok(_) => false, Err(e) => f(e) } }
        pub fn ok(self) -> Option<T> { match self { Ok(x) => Some(x), Err(_) => None } }
        pub fn err(self) -> Option<E> { match self { Ok(_) => None, Err(e) => Some(e) } }
        pub fn unwrap_or(self, d: T) -> T { match self { Ok(x) => x, Err(_) => d } }
        pub fn unwrap_or_else<F: FnOnce(E) -> T>(self, f: F) -> T { match self { Ok(x) => x, Err(e) => f(e) } }
        pub fn map<U, F: FnOnce(T) -> U>(self, f: F) -> Result<U, E> { match self { Ok(x) => Ok(f(x)), Err(e) => Err(e) } }
        pub fn map_err<G, F: FnOnce(E) -> G>(self, f: F) -> Result<T, G> { match self { Ok(x) => Ok(x), Err(e) => Err(f(e)) } }
        pub fn map_or<U, F: FnOnce(T) -> U>(self, d: U, f: F) -> U { match self { Ok(x) => f(x), Err(_) => d } }
        pub fn and_then<U, F: FnOnce(T) -> Result<U, E>>(self, f: F) -> Result<U, E> { match self { Ok(x) => f(x), Err(e) => Err(e) } }
        pub fn or_else<G, F: FnOnce(E) -> Result<T, G>>(self, f: F) -> Result<T, G> { match self { Ok(x) => Ok(x), Err(e) => f(e) } }
        pub fn as_ref(&self) -> Result<&T, &E> { match self { Ok(x) => Ok(x), Err(e) => Err(e) } }
    }
    impl<T, E: Debug> Result<T, E> {
        pub fn unwrap(self) -> T {
            match self { Ok(x) => x, Err(e) => panic!("called `Result::unwrap()` on an `Err` value: {:?}", e) }
        }
        pub fn expect(self, msg: &str) -> T { match self { Ok(x) => x, Err(e) => panic!("{}: {:?}", msg, e) } }
    }
    impl<T: Debug, E> Result<T, E> {
        pub fn unwrap_err(self) -> E {
            match self { Ok(x) => panic!("called `Result::unwrap_err()` on an `Ok` value: {:?}", x), Err(e) => e }
        }
    }
    impl<T, E> Result<T, E> {
        pub fn as_mut(&mut self) -> Result<&mut T, &mut E> { match self { Ok(x) => Ok(x), Err(e) => Err(e) } }
        pub fn expect_err(self, why: &str) -> E where T: crate::fmt::Debug { match self { Ok(x) => panic!("{why}: {x:?}"), Err(e) => e } }
        pub fn as_deref(&self) -> Result<&T::Target, &E> where T: crate::ops::Deref { match self { Ok(x) => Ok(x.deref()), Err(e) => Err(e) } }
    }
    impl<T, E> Result<Result<T, E>, E> {
        pub fn flatten(self) -> Result<T, E> { match self { Ok(x) => x, Err(e) => Err(e) } }
    }
    impl<T: Default, E> Result<T, E> {
        pub fn unwrap_or_default(self) -> T { match self { Ok(x) => x, Err(_) => T::default() } }
    }
}

pub mod iter {
    use crate::cmp::Ordering;
    /// Every library iterator: a table with `next`, and maybe `back` and `len`.
    pub struct Iter<T>(T);

    fn map_<T, B, F: FnMut(T) -> B>(i: Iter<T>, f: F) -> Iter<B> { luau!("rt.map($i, $f:slot)") }
    fn filter_<T, F: FnMut(&T) -> bool>(i: Iter<T>, f: F) -> Iter<T> { luau!("rt.filter($i, $f:slot)") }
    fn filter_map_<T, B, F: FnMut(T) -> Option<B>>(i: Iter<T>, f: F) -> Iter<B> { luau!("rt.filter_map($i, $f:args)") }
    fn enumerate_<T>(i: Iter<T>) -> Iter<(usize, T)> { luau!("rt.enumerate($i, $nullable(T))") }
    fn zip_<T, U>(a: Iter<T>, b: Iter<U>) -> Iter<(T, U)> { luau!("rt.zip($a, $b, $nullable(T), $nullable(U))") }
    fn chain_<T>(a: Iter<T>, b: Iter<T>) -> Iter<T> { luau!("rt.chain($a, $b)") }
    fn rev_<T>(i: Iter<T>) -> Iter<T> { luau!("rt.rev($i)") }
    fn take_<T>(i: Iter<T>, n: usize) -> Iter<T> { luau!("rt.take($i, $n)") }
    fn skip_<T>(i: Iter<T>, n: usize) -> Iter<T> { luau!("rt.skip($i, $n)") }
    fn step_by_<T>(i: Iter<T>, n: usize) -> Iter<T> { luau!("rt.step_by($i, $n)") }
    fn take_while_<T, F: FnMut(&T) -> bool>(i: Iter<T>, f: F) -> Iter<T> { luau!("rt.take_while($i, $f:slot)") }
    fn skip_while_<T, F: FnMut(&T) -> bool>(i: Iter<T>, f: F) -> Iter<T> { luau!("rt.skip_while($i, $f:slot)") }
    fn inspect_<T, F: FnMut(&T)>(i: Iter<T>, f: F) -> Iter<T> { luau!("rt.inspect($i, $f:slot)") }
    fn collect_<T>(i: Iter<T>) -> Vec<T> { luau!("rt.collect($i)") }
    fn join_<T>(i: Iter<T>) -> String { luau!("table.concat(rt.collect($i))") }
    fn from_next_<T, F: FnMut() -> Option<T>>(f: F) -> Iter<T> { luau!("rt.from_next($f)") }
    fn range_<T>(a: T, b: T) -> Iter<T> { luau!("rt.range($a, $b)") }
    fn count_<T>(i: Iter<T>) -> usize { luau!("rt.count($i)") }
    fn len_<T>(i: &Iter<T>) -> usize { luau!("rt.iter_len($i)") }
    fn peek_<T>(i: &mut Iter<T>) -> Option<&T> { luau!("rt.peek($i)") }

    pub trait Iterator {
        type Item;
        fn next(&mut self) -> Option<Self::Item>;
        fn __iter(self) -> Iter<Self::Item> { let mut it = self; from_next_(move || it.next()) }

        fn map<B, F: FnMut(Self::Item) -> B>(self, f: F) -> Iter<B> { map_(self.__iter(), f) }
        fn filter<F: FnMut(&Self::Item) -> bool>(self, f: F) -> Iter<Self::Item> { filter_(self.__iter(), f) }
        fn filter_map<B, F: FnMut(Self::Item) -> Option<B>>(self, f: F) -> Iter<B> { filter_map_(self.__iter(), f) }
        fn flat_map<U: IntoIterator, F: FnMut(Self::Item) -> U>(self, f: F) -> Iter<U::Item> { self.map(f).flatten() }
        fn flatten(self) -> Iter<<Self::Item as IntoIterator>::Item> where Self::Item: IntoIterator {
            let mut outer = self.__iter();
            let mut inner: Option<Iter<<Self::Item as IntoIterator>::Item>> = None;
            from_next_(move || loop {
                if let Some(i) = &mut inner {
                    if let Some(x) = i.next() { return Some(x); }
                }
                match outer.next() {
                    Some(next) => inner = Some(next.into_iter().__iter()),
                    None => return None,
                }
            })
        }
        fn enumerate(self) -> Iter<(usize, Self::Item)> { enumerate_(self.__iter()) }
        fn zip<U: IntoIterator>(self, o: U) -> Iter<(Self::Item, U::Item)> { zip_(self.__iter(), o.into_iter().__iter()) }
        fn chain<U: IntoIterator<Item = Self::Item>>(self, o: U) -> Iter<Self::Item> { chain_(self.__iter(), o.into_iter().__iter()) }
        fn rev(self) -> Iter<Self::Item> { rev_(self.__iter()) }
        fn take(self, n: usize) -> Iter<Self::Item> { take_(self.__iter(), n) }
        fn skip(self, n: usize) -> Iter<Self::Item> { skip_(self.__iter(), n) }
        fn step_by(self, n: usize) -> Iter<Self::Item> { step_by_(self.__iter(), n) }
        fn take_while<F: FnMut(&Self::Item) -> bool>(self, f: F) -> Iter<Self::Item> { take_while_(self.__iter(), f) }
        fn skip_while<F: FnMut(&Self::Item) -> bool>(self, f: F) -> Iter<Self::Item> { skip_while_(self.__iter(), f) }
        fn inspect<F: FnMut(&Self::Item)>(self, f: F) -> Iter<Self::Item> { inspect_(self.__iter(), f) }
        fn peekable(self) -> Iter<Self::Item> { self.__iter() }
        fn fuse(self) -> Iter<Self::Item> { self.__iter() }
        fn by_ref(&mut self) -> &mut Self { self }
        fn cloned<T: Clone>(self) -> Iter<T> where Self: Iterator<Item = &T> { map_(self.__iter(), |x: &T| x.clone()) }
        fn copied<T: Clone>(self) -> Iter<T> where Self: Iterator<Item = &T> { map_(self.__iter(), |x: &T| x.clone()) }

        fn collect<B: FromIterator<Self::Item>>(self) -> B { B::from_iter(self.__iter()) }
        fn count(self) -> usize { count_(self.__iter()) }
        fn len(&self) -> usize where Self: ExactSizeIterator { self.__len() }
        fn last(self) -> Option<Self::Item> {
            let mut out = None;
            for x in self.__iter() { out = Some(x); }
            out
        }
        fn nth(&mut self, n: usize) -> Option<Self::Item> {
            for _ in 0..n { self.next()?; }
            self.next()
        }
        fn for_each<F: FnMut(Self::Item)>(self, f: F) { for x in self.__iter() { f(x); } }
        fn fold<B, F: FnMut(B, Self::Item) -> B>(self, init: B, f: F) -> B {
            let mut acc = init;
            for x in self.__iter() { acc = f(acc, x); }
            acc
        }
        fn try_fold<B, F: FnMut(B, Self::Item) -> R, R: __Try<Output = B>>(&mut self, init: B, f: F) -> R {
            let mut acc = init;
            while let Some(x) = self.next() {
                match f(acc, x).__branch() { Ok(next) => acc = next, Err(out) => return out }
            }
            R::__from(acc)
        }
        fn try_for_each<F: FnMut(Self::Item) -> R, R: __Try<Output = ()>>(&mut self, f: F) -> R {
            while let Some(x) = self.next() { if let Err(out) = f(x).__branch() { return out; } }
            R::__from(())
        }
        fn map_while<B, F: FnMut(Self::Item) -> Option<B>>(self, f: F) -> Iter<B> {
            let mut it = self.__iter();
            from_next_(move || { let x = it.next()?; f(x) })
        }
        fn cycle(self) -> Iter<Self::Item> where Self::Item: Clone {
            let all: Vec<Self::Item> = self.__iter().collect();
            let mut i = 0;
            from_next_(move || {
                if all.is_empty() { return None; }
                if i == all.len() { i = 0; }
                i += 1;
                Some(all[i - 1].clone())
            })
        }
        fn is_sorted(self) -> bool where Self::Item: PartialOrd {
            let mut it = self.__iter();
            let Some(mut last) = it.next() else { return true };
            for x in it { if !(last <= x) { return false; } last = x; }
            true
        }
        fn reduce<F: FnMut(Self::Item, Self::Item) -> Self::Item>(self, f: F) -> Option<Self::Item> {
            let mut it = self.__iter();
            let mut acc = it.next()?;
            for x in it { acc = f(acc, x); }
            Some(acc)
        }
        fn scan<S, B, F: FnMut(&mut S, Self::Item) -> Option<B>>(self, init: S, f: F) -> Iter<B> {
            let mut state = init;
            let mut it = self.__iter();
            from_next_(move || { let x = it.next()?; f(&mut state, x) })
        }
        fn all<F: FnMut(Self::Item) -> bool>(&mut self, f: F) -> bool {
            while let Some(x) = self.next() { if !f(x) { return false; } }
            true
        }
        fn any<F: FnMut(Self::Item) -> bool>(&mut self, f: F) -> bool {
            while let Some(x) = self.next() { if f(x) { return true; } }
            false
        }
        fn find<F: FnMut(&Self::Item) -> bool>(&mut self, f: F) -> Option<Self::Item> {
            while let Some(x) = self.next() { if f(&x) { return Some(x); } }
            None
        }
        fn find_map<B, F: FnMut(Self::Item) -> Option<B>>(&mut self, f: F) -> Option<B> {
            while let Some(x) = self.next() { if let Some(y) = f(x) { return Some(y); } }
            None
        }
        fn position<F: FnMut(Self::Item) -> bool>(&mut self, f: F) -> Option<usize> {
            let mut i = 0;
            while let Some(x) = self.next() { if f(x) { return Some(i); } i += 1; }
            None
        }
        fn sum<S: Sum<Self::Item>>(self) -> S { S::sum(self.__iter()) }
        fn product<S: Product<Self::Item>>(self) -> S { S::product(self.__iter()) }
        fn max(self) -> Option<Self::Item> where Self::Item: Ord { self.max_by(|a, b| a.cmp(b)) }
        fn min(self) -> Option<Self::Item> where Self::Item: Ord { self.min_by(|a, b| a.cmp(b)) }
        fn max_by<F: FnMut(&Self::Item, &Self::Item) -> Ordering>(self, f: F) -> Option<Self::Item> {
            let mut it = self.__iter();
            let mut best = it.next()?;
            for x in it { if f(&best, &x) != Ordering::Greater { best = x; } }
            Some(best)
        }
        fn min_by<F: FnMut(&Self::Item, &Self::Item) -> Ordering>(self, f: F) -> Option<Self::Item> {
            let mut it = self.__iter();
            let mut best = it.next()?;
            for x in it { if f(&best, &x) == Ordering::Greater { best = x; } }
            Some(best)
        }
        fn max_by_key<K: Ord, F: FnMut(&Self::Item) -> K>(self, f: F) -> Option<Self::Item> {
            let mut it = self.__iter();
            let mut best = it.next()?;
            let mut key = f(&best);
            for x in it { let k = f(&x); if key.cmp(&k) != Ordering::Greater { best = x; key = k; } }
            Some(best)
        }
        fn min_by_key<K: Ord, F: FnMut(&Self::Item) -> K>(self, f: F) -> Option<Self::Item> {
            let mut it = self.__iter();
            let mut best = it.next()?;
            let mut key = f(&best);
            for x in it { let k = f(&x); if key.cmp(&k) == Ordering::Greater { best = x; key = k; } }
            Some(best)
        }
        fn partition<B: Default + Extend<Self::Item>, F: FnMut(&Self::Item) -> bool>(self, f: F) -> (B, B) {
            let mut yes = Vec::new();
            let mut no = Vec::new();
            for x in self.__iter() { if f(&x) { yes.push(x); } else { no.push(x); } }
            let (mut a, mut b) = (B::default(), B::default());
            a.extend(yes);
            b.extend(no);
            (a, b)
        }
        fn unzip<A, B, C: Default + Extend<A>, D: Default + Extend<B>>(self) -> (C, D) where Self: Iterator<Item = (A, B)> {
            let mut xs = Vec::new();
            let mut ys = Vec::new();
            for (x, y) in self.__iter() { xs.push(x); ys.push(y); }
            let (mut a, mut b) = (C::default(), D::default());
            a.extend(xs);
            b.extend(ys);
            (a, b)
        }
        fn ne<U: IntoIterator>(self, o: U) -> bool where Self::Item: PartialEq<U::Item> { !self.eq(o) }
        fn partial_cmp<U: IntoIterator>(self, o: U) -> Option<Ordering> where Self::Item: PartialOrd<U::Item> {
            let mut b = o.into_iter().__iter();
            for x in self.__iter() {
                let Some(y) = b.next() else { return Some(Ordering::Greater) };
                let c = x.partial_cmp(&y);
                if c != Some(Ordering::Equal) { return c; }
            }
            Some(if b.next().is_some() { Ordering::Less } else { Ordering::Equal })
        }
        fn cmp<U: IntoIterator<Item = Self::Item>>(self, o: U) -> Ordering where Self::Item: Ord {
            let mut b = o.into_iter().__iter();
            for x in self.__iter() {
                let Some(y) = b.next() else { return Ordering::Greater };
                let c = Ord::cmp(&x, &y);
                if c != Ordering::Equal { return c; }
            }
            if b.next().is_some() { Ordering::Less } else { Ordering::Equal }
        }
        fn lt<U: IntoIterator>(self, o: U) -> bool where Self::Item: PartialOrd<U::Item> { self.partial_cmp(o) == Some(Ordering::Less) }
        fn le<U: IntoIterator>(self, o: U) -> bool where Self::Item: PartialOrd<U::Item> { matches!(self.partial_cmp(o), Some(Ordering::Less | Ordering::Equal)) }
        fn gt<U: IntoIterator>(self, o: U) -> bool where Self::Item: PartialOrd<U::Item> { self.partial_cmp(o) == Some(Ordering::Greater) }
        fn ge<U: IntoIterator>(self, o: U) -> bool where Self::Item: PartialOrd<U::Item> { matches!(self.partial_cmp(o), Some(Ordering::Greater | Ordering::Equal)) }
        fn eq<U: IntoIterator>(self, o: U) -> bool where Self::Item: PartialEq<U::Item> {
            let mut a = self.__iter();
            let mut b = o.into_iter().__iter();
            loop {
                match (a.next(), b.next()) {
                    (Some(x), Some(y)) => if x != y { return false; },
                    (None, None) => return true,
                    _ => return false,
                }
            }
        }
    }
    pub trait ExactSizeIterator: Iterator { fn __len(&self) -> usize; }
    impl<T> ExactSizeIterator for Iter<T> { fn __len(&self) -> usize { len_(self) } }
    pub trait DoubleEndedIterator: Iterator {
        fn next_back(&mut self) -> Option<Self::Item>;
        fn nth_back(&mut self, n: usize) -> Option<Self::Item> { for _ in 0..n { self.next_back()?; } self.next_back() }
        fn rfind<F: FnMut(&Self::Item) -> bool>(&mut self, f: F) -> Option<Self::Item> {
            while let Some(x) = self.next_back() { if f(&x) { return Some(x); } }
            None
        }
        fn rfold<B, F: FnMut(B, Self::Item) -> B>(self, init: B, f: F) -> B {
            let mut it = self;
            let mut acc = init;
            while let Some(x) = it.next_back() { acc = f(acc, x); }
            acc
        }
        fn rposition<F: FnMut(Self::Item) -> bool>(&mut self, f: F) -> Option<usize> where Self: ExactSizeIterator {
            let mut i = self.__len();
            while let Some(x) = self.next_back() { i -= 1; if f(x) { return Some(i); } }
            None
        }
    }
    impl<T: __Step> DoubleEndedIterator for Range<T> { fn next_back(&mut self) -> Option<T> { T::__back(self) } }
    impl<T: __Step> DoubleEndedIterator for RangeInclusive<T> { fn next_back(&mut self) -> Option<T> { T::__back_in(self) } }
    impl<T: __Step> ExactSizeIterator for Range<T> { fn __len(&self) -> usize { self.clone().count() } }
    impl<T> DoubleEndedIterator for Iter<T> { fn next_back(&mut self) -> Option<T> { luau!("rt.back($self)()") } }
    impl<T> Iter<T> {
        pub fn peek(&mut self) -> Option<&T> { peek_(self) }
        pub fn next_if_eq(&mut self, x: &T) -> Option<T> where T: PartialEq { self.next_if(|y| *y == *x) }
        pub fn next_if<F: FnOnce(&T) -> bool>(&mut self, f: F) -> Option<T> {
            if let Some(x) = peek_(self) { if f(x) { return self.next(); } }
            None
        }
    }
    pub type Peekable<I> = Iter<<I as Iterator>::Item>;
    impl<T> Iterator for Iter<T> {
        type Item = T;
        fn next(&mut self) -> Option<T> { luau!("$self.next()") }
        fn __iter(self) -> Iter<T> { luau!("$self") }
    }
    impl<I: Iterator> Iterator for &mut I {
        type Item = I::Item;
        fn next(&mut self) -> Option<I::Item> { I::next(*self) }
    }
    impl<I: Iterator> Iterator for Box<I> {
        type Item = I::Item;
        fn next(&mut self) -> Option<I::Item> { I::next(&mut **self) }
    }

    pub trait IntoIterator { type Item; type IntoIter: Iterator<Item = Self::Item>; fn into_iter(self) -> Self::IntoIter; }
    impl<I: Iterator> IntoIterator for I {
        type Item = I::Item;
        type IntoIter = I;
        fn into_iter(self) -> I { luau!("$self") }
    }
    impl<T> IntoIterator for Vec<T> { type Item = T; type IntoIter = Iter<T>; fn into_iter(self) -> Iter<T> { luau!("rt.iter($self)") } }
    impl<T, const N: usize> IntoIterator for [T; N] { type Item = T; type IntoIter = Iter<T>; fn into_iter(self) -> Iter<T> { luau!("rt.iter($self)") } }
    impl<T> IntoIterator for &Vec<T> { type Item = &T; type IntoIter = Iter<&T>; fn into_iter(self) -> Iter<&T> { luau!("rt.iter($self)") } }
    impl<T> IntoIterator for &[T] { type Item = &T; type IntoIter = Iter<&T>; fn into_iter(self) -> Iter<&T> { luau!("rt.iter($self)") } }
    impl<T, const N: usize> IntoIterator for &[T; N] { type Item = &T; type IntoIter = Iter<&T>; fn into_iter(self) -> Iter<&T> { luau!("rt.iter($self)") } }
    impl<T> IntoIterator for &mut Vec<T> { type Item = &mut T; type IntoIter = Iter<&mut T>; fn into_iter(self) -> Iter<&mut T> { self.iter_mut() } }
    impl<T> IntoIterator for &mut [T] { type Item = &mut T; type IntoIter = Iter<&mut T>; fn into_iter(self) -> Iter<&mut T> { self.iter_mut() } }
    impl<T, const N: usize> IntoIterator for &mut [T; N] { type Item = &mut T; type IntoIter = Iter<&mut T>; fn into_iter(self) -> Iter<&mut T> { self.iter_mut() } }

    use crate::ops::{__Try, Range, RangeFrom, RangeInclusive};
    //@each T: i8 i16 i32 i64 isize u8 u16 u32 u64 usize
    impl __Step for __T {
        fn __bump(x: &mut __T) -> __T { let old = *x; *x += 1; old }
        fn __next(r: &mut Range<__T>) -> Option<__T> { luau!("rt.next_range($r)") }
        fn __iter(r: Range<__T>) -> Iter<__T> { range_(r.start, r.end) }
        fn __next_in(r: &mut RangeInclusive<__T>) -> Option<__T> { luau!("rt.next_inclusive($r)") }
        fn __iter_in(r: RangeInclusive<__T>) -> Iter<__T> { luau!("rt.range_inclusive($r)") }
        fn __back(r: &mut Range<__T>) -> Option<__T> { if r.start < r.end { r.end -= 1; Some(r.end) } else { None } }
        fn __back_in(r: &mut RangeInclusive<__T>) -> Option<__T> { luau!("rt.back_inclusive($r)") }
    }
    impl Sum<__T> for __T { fn sum<I: Iterator<Item = __T>>(i: I) -> __T { let mut t = 0; for x in i { t += x; } t } }
    impl Sum<&__T> for __T { fn sum<I: Iterator<Item = &__T>>(i: I) -> __T { let mut t = 0; for x in i { t += *x; } t } }
    impl Product<__T> for __T { fn product<I: Iterator<Item = __T>>(i: I) -> __T { let mut t = 1; for x in i { t *= x; } t } }
    impl Product<&__T> for __T { fn product<I: Iterator<Item = &__T>>(i: I) -> __T { let mut t = 1; for x in i { t *= *x; } t } }
    //@end
    impl __Step for char {
        fn __bump(x: &mut char) -> char { let old = *x; *x = char::from_u32(old as u32 + 1).unwrap(); old }
        fn __next(r: &mut Range<char>) -> Option<char> { if r.start < r.end { Some(char::__bump(&mut r.start)) } else { None } }
        fn __iter(r: Range<char>) -> Iter<char> { luau!("rt.range_chars($r, 1)") }
        fn __next_in(r: &mut RangeInclusive<char>) -> Option<char> { luau!("rt.next_char($r)") }
        fn __iter_in(r: RangeInclusive<char>) -> Iter<char> { luau!("rt.range_chars($r, 0)") }
        fn __back(r: &mut Range<char>) -> Option<char> {
            let last = r.clone().__iter().last()?;
            r.end = last;
            Some(last)
        }
        fn __back_in(r: &mut RangeInclusive<char>) -> Option<char> { luau!("rt.back_char($r)") }
    }
    impl Iter<char> { pub fn as_str(&self) -> &str { luau!("rt.text_left($self)") } }
    /// What a range can count.
    pub trait __Step: Clone {
        fn __bump(x: &mut Self) -> Self;
        fn __next(r: &mut Range<Self>) -> Option<Self>;
        fn __iter(r: Range<Self>) -> Iter<Self>;
        fn __next_in(r: &mut RangeInclusive<Self>) -> Option<Self>;
        fn __iter_in(r: RangeInclusive<Self>) -> Iter<Self>;
        fn __back(r: &mut Range<Self>) -> Option<Self>;
        fn __back_in(r: &mut RangeInclusive<Self>) -> Option<Self>;
    }
    impl<T: __Step> Iterator for Range<T> {
        type Item = T;
        fn next(&mut self) -> Option<T> { T::__next(self) }
        fn __iter(self) -> Iter<T> { T::__iter(self) }
    }
    impl<T: __Step> Iterator for RangeInclusive<T> {
        type Item = T;
        fn next(&mut self) -> Option<T> { T::__next_in(self) }
        fn __iter(self) -> Iter<T> { T::__iter_in(self) }
    }
    impl<T: __Step> Iterator for RangeFrom<T> {
        type Item = T;
        fn next(&mut self) -> Option<T> { Some(T::__bump(&mut self.start)) }
    }
    pub trait Sum<A = Self> { fn sum<I: Iterator<Item = A>>(i: I) -> Self; }
    pub trait Product<A = Self> { fn product<I: Iterator<Item = A>>(i: I) -> Self; }
    impl<T, U: Sum<T>> Sum<Option<T>> for Option<U> { fn sum<I: Iterator<Item = Option<T>>>(i: I) -> Option<U> { let all: Option<Vec<T>> = i.collect(); Some(U::sum(all?.into_iter())) } }
    impl<T, E, U: Sum<T>> Sum<Result<T, E>> for Result<U, E> { fn sum<I: Iterator<Item = Result<T, E>>>(i: I) -> Result<U, E> { let all: Result<Vec<T>, E> = i.collect(); Ok(U::sum(all?.into_iter())) } }
    impl<T, U: Product<T>> Product<Option<T>> for Option<U> { fn product<I: Iterator<Item = Option<T>>>(i: I) -> Option<U> { let all: Option<Vec<T>> = i.collect(); Some(U::product(all?.into_iter())) } }
    impl<T, E, U: Product<T>> Product<Result<T, E>> for Result<U, E> { fn product<I: Iterator<Item = Result<T, E>>>(i: I) -> Result<U, E> { let all: Result<Vec<T>, E> = i.collect(); Ok(U::product(all?.into_iter())) } }
    //@each T: f32 f64
    impl Sum<__T> for __T { fn sum<I: Iterator<Item = __T>>(i: I) -> __T { let mut t = -0.0; for x in i { t += x; } t } }
    impl Sum<&__T> for __T { fn sum<I: Iterator<Item = &__T>>(i: I) -> __T { let mut t = -0.0; for x in i { t += *x; } t } }
    impl Product<__T> for __T { fn product<I: Iterator<Item = __T>>(i: I) -> __T { let mut t = 1.0; for x in i { t *= x; } t } }
    impl Product<&__T> for __T { fn product<I: Iterator<Item = &__T>>(i: I) -> __T { let mut t = 1.0; for x in i { t *= *x; } t } }
    //@end

    pub trait FromIterator<A> { fn from_iter<I: IntoIterator<Item = A>>(iter: I) -> Self; }
    impl<T> FromIterator<T> for Vec<T> {
        fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Vec<T> { collect_(iter.into_iter().__iter()) }
    }
    impl<T> FromIterator<T> for Box<[T]> { fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self { let v: Vec<T> = iter.into_iter().collect(); v.into_boxed_slice() } }
    impl FromIterator<()> for () { fn from_iter<I: IntoIterator<Item = ()>>(iter: I) -> Self { for _ in iter {} } }
    impl FromIterator<char> for String {
        fn from_iter<I: IntoIterator<Item = char>>(iter: I) -> String { join_(iter.into_iter().__iter()) }
    }
    impl FromIterator<&char> for String {
        fn from_iter<I: IntoIterator<Item = &char>>(iter: I) -> String { join_(iter.into_iter().__iter()) }
    }
    impl FromIterator<String> for String {
        fn from_iter<I: IntoIterator<Item = String>>(iter: I) -> String { join_(iter.into_iter().__iter()) }
    }
    impl FromIterator<&str> for String {
        fn from_iter<I: IntoIterator<Item = &str>>(iter: I) -> String { join_(iter.into_iter().__iter()) }
    }
    impl<T, C: FromIterator<T>> FromIterator<Option<T>> for Option<C> {
        fn from_iter<I: IntoIterator<Item = Option<T>>>(iter: I) -> Option<C> {
            let mut all = Vec::new();
            for x in iter { all.push(x?); }
            Some(C::from_iter(all))
        }
    }
    impl<T, E, C: FromIterator<T>> FromIterator<Result<T, E>> for Result<C, E> {
        fn from_iter<I: IntoIterator<Item = Result<T, E>>>(iter: I) -> Result<C, E> {
            let mut all = Vec::new();
            for x in iter { all.push(x?); }
            Ok(C::from_iter(all))
        }
    }
    pub trait Extend<A> { fn extend<I: IntoIterator<Item = A>>(&mut self, iter: I); }
    impl<T> Extend<T> for Vec<T> { fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) { for x in iter { self.push(x); } } }
    impl<T: Copy> Extend<&T> for Vec<T> { fn extend<I: IntoIterator<Item = &T>>(&mut self, iter: I) { for x in iter { self.push(*x); } } }
    impl Extend<char> for String { fn extend<I: IntoIterator<Item = char>>(&mut self, iter: I) { for x in iter { self.push(x); } } }
    impl Extend<&str> for String { fn extend<I: IntoIterator<Item = &str>>(&mut self, iter: I) { for x in iter { self.push_str(x); } } }
    impl Extend<String> for String { fn extend<I: IntoIterator<Item = String>>(&mut self, iter: I) { for x in iter { self.push_str(&x); } } }

    pub fn from_fn<T, F: FnMut() -> Option<T>>(f: F) -> Iter<T> { from_next_(f) }
    pub fn once<T>(x: T) -> Iter<T> { luau!("rt.once($x:slot)") }
    pub fn empty<T>() -> Iter<T> { luau!("rt.once(nil)") }
    pub fn repeat_with<T, F: FnMut() -> T>(f: F) -> Iter<T> { from_next_(move || Some(f())) }
    pub fn repeat_n<T: Clone>(x: T, n: usize) -> Iter<T> { repeat(x).take(n) }
    pub fn zip<A: IntoIterator, B: IntoIterator>(a: A, b: B) -> Iter<(A::Item, B::Item)> { a.into_iter().zip(b) }
    pub fn repeat<T: Clone>(x: T) -> Iter<T> { from_next_(move || Some(x.clone())) }
    pub fn successors<T: Clone, F: FnMut(&T) -> Option<T>>(first: Option<T>, f: F) -> Iter<T> {
        let mut next = first;
        from_next_(move || { let x = next.take()?; next = f(&x); Some(x) })
    }
    impl<T: crate::fmt::Debug> crate::fmt::Debug for Iter<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { f.write_str("Iter(..)") }
    }
}

pub mod vec {
    use crate::cmp::Ordering;
    use crate::iter::Iter;
    use crate::ops::__Bounds;
    pub struct Vec<T>(T);
    impl<T> Vec<T> {
        pub fn new() -> Vec<T> { luau!("{}") }
        pub fn with_capacity(n: usize) -> Vec<T> { luau!("{}") }
        pub fn push(&mut self, x: T) { luau!("table.insert($self, $x:slot)") }
        pub fn pop(&mut self) -> Option<T> { luau!("table.remove($self)") }
        pub fn clear(&mut self) { luau!("table.clear($self)") }
        pub fn insert(&mut self, i: usize, x: T) { luau!("rt.vec_insert($self, $i, $x:slot)") }
        pub fn remove(&mut self, i: usize) -> T { luau!("@slot rt.vec_remove($self, $i)") }
        pub fn swap_remove(&mut self, i: usize) -> T { luau!("@slot rt.vec_swap_remove($self, $i)") }
        pub fn truncate(&mut self, n: usize) { luau!("rt.vec_truncate($self, $n)") }
        pub fn append(&mut self, o: &mut Vec<T>) { luau!("rt.vec_append($self, $o)") }
        pub fn drain<R: __Bounds>(&mut self, r: R) -> Iter<T> { drain_(self, r.__lo(), r.__hi(self.len())) }
        pub fn split_off(&mut self, at: usize) -> Vec<T> { luau!("rt.vec_split_off($self, $at)") }
        pub fn retain<F: FnMut(&T) -> bool>(&mut self, f: F) { luau!("rt.vec_retain($self, $f:slot)") }
        pub fn retain_mut<F: FnMut(&mut T) -> bool>(&mut self, f: F) {
            let mut i = 0;
            while i < self.len() { if f(&mut self[i]) { i += 1; } else { self.remove(i); } }
        }
        pub fn dedup_by_key<K: PartialEq, F: FnMut(&mut T) -> K>(&mut self, f: F) {
            let mut i = 1;
            while i < self.len() {
                if f(&mut self[i]) == f(&mut self[i - 1]) { self.remove(i); } else { i += 1; }
            }
        }
        pub fn as_slice(&self) -> &[T] { luau!("$self") }
        pub fn as_mut_slice(&mut self) -> &mut [T] { luau!("$self") }
        pub fn into_boxed_slice(self) -> Box<[T]> { luau!("$self") }
        pub fn reserve(&mut self, n: usize) { luau!("") }
        pub fn shrink_to_fit(&mut self) { luau!("") }
    }
    fn drain_<T>(v: &mut Vec<T>, lo: usize, hi: usize) -> Iter<T> { luau!("rt.vec_drain($v, $lo, $hi)") }
    impl<T> Vec<T> {
        pub fn dedup_by<F: FnMut(&mut T, &mut T) -> bool>(&mut self, mut same: F) {
            let mut kept = 0;
            for i in 0..self.len() {
                if i > 0 && same_as_kept(self, i, kept - 1, &mut same) { continue; }
                self.swap(i, kept);
                kept += 1;
            }
            self.truncate(kept);
        }
        pub fn pop_if<F: FnOnce(&mut T) -> bool>(&mut self, f: F) -> Option<T> {
            let last = self.last_mut()?;
            if f(last) { self.pop() } else { None }
        }
    }
    fn same_as_kept<T, F: FnMut(&mut T, &mut T) -> bool>(all: &mut Vec<T>, i: usize, k: usize, same: &mut F) -> bool {
        same(&mut all[i], &mut all[k])
    }
    impl<T: Clone> Vec<T> {
        pub fn resize(&mut self, n: usize, x: T) {
            self.truncate(n);
            while self.len() < n { self.push(x.clone()); }
        }
        pub fn extend_from_slice(&mut self, o: &[T]) { for x in o { self.push(x.clone()); } }
    }
    impl<T: PartialEq> Vec<T> {
        pub fn dedup(&mut self) {
            let mut i = 1;
            while i < self.len() { if self[i] == self[i - 1] { self.remove(i); } else { i += 1; } }
        }
    }

    fn sort_by_<T, F: FnMut(&T, &T) -> Ordering>(v: &mut [T], f: F) { luau!("rt.sort_by($v, $f:slot)") }
    fn indexed_<T, F: FnMut(usize) -> T>(n: usize, f: F) -> Iter<T> { luau!("rt.indexed($n, $f:slot)") }
    impl<T> Vec<T> {
        pub fn resize_with<F: FnMut() -> T>(&mut self, n: usize, f: F) {
            self.truncate(n);
            while self.len() < n { self.push(f()); }
        }
        pub fn splice<R: __Bounds, I: IntoIterator<Item = T>>(&mut self, r: R, with: I) -> Iter<T> {
            let lo = r.__lo();
            let old: Vec<T> = self.drain(r).collect();
            let mut tail = self.split_off(lo);
            self.extend(with);
            self.append(&mut tail);
            old.into_iter()
        }
    }
    impl<T> [T] {
        pub fn fill_with<F: FnMut() -> T>(&mut self, mut f: F) { for i in 0..self.len() { self[i] = f(); } }
        pub fn is_sorted_by_key<K: PartialOrd, F: FnMut(&T) -> K>(&self, mut f: F) -> bool {
            let keys: Vec<K> = self.iter().map(|x| f(x)).collect();
            keys.is_sorted()
        }
        pub fn sort_by_cached_key<K: Ord, F: FnMut(&T) -> K>(&mut self, mut f: F) {
            let keys: Vec<K> = self.iter().map(|x| f(x)).collect();
            let mut order: Vec<usize> = (0..self.len()).collect();
            order.sort_by(|a, b| keys[*a].cmp(&keys[*b]));
            reorder_(self, &order);
        }
        pub fn chunk_by<F: FnMut(&T, &T) -> bool>(&self, mut f: F) -> Iter<&[T]> {
            let mut out: Vec<&[T]> = Vec::new();
            let mut from = 0;
            for i in 1..self.len() + 1 {
                if i == self.len() { if from < i { out.push(&self[from..i]); } } else if !f(&self[i - 1], &self[i]) { out.push(&self[from..i]); from = i; }
            }
            out.into_iter()
        }
        pub fn split_at_checked(&self, i: usize) -> Option<(&[T], &[T])> { if i <= self.len() { Some(self.split_at(i)) } else { None } }
    }
    fn reorder_<T>(all: &mut [T], order: &[usize]) { luau!("rt.reorder($all, $order)") }
    impl<T: Clone> [T] {
        pub fn copy_from_slice(&mut self, o: &[T]) {
            assert!(self.len() == o.len(), "copy_from_slice: source slice length ({}) does not match destination slice length ({})", o.len(), self.len());
            for i in 0..o.len() { self[i] = o[i].clone(); }
        }
        pub fn clone_from_slice(&mut self, o: &[T]) {
            assert!(self.len() == o.len(), "destination and source slices have different lengths");
            for i in 0..o.len() { self[i] = o[i].clone(); }
        }
        pub fn repeat(&self, n: usize) -> Vec<T> { let mut out = Vec::new(); for _ in 0..n { out.extend_from_slice(self); } out }
    }
    impl<T: PartialOrd> [T] { pub fn is_sorted(&self) -> bool { self.iter().is_sorted() } }
    impl<T> [T] {
        pub fn chunks_exact(&self, n: usize) -> Iter<&[T]> {
            assert!(n != 0, "chunk size must be non-zero");
            let whole = self.len() / n * n;
            self[..whole].chunks(n)
        }
        pub fn rchunks(&self, n: usize) -> Iter<&[T]> {
            assert!(n != 0, "chunk size must be non-zero");
            let mut out: Vec<&[T]> = Vec::new();
            let mut end = self.len();
            while end > 0 { let start = end.saturating_sub(n); out.push(&self[start..end]); end = start; }
            out.into_iter()
        }
        pub fn split<F: FnMut(&T) -> bool>(&self, f: F) -> Iter<&[T]> {
            let mut out: Vec<&[T]> = Vec::new();
            let mut start = 0;
            for i in 0..self.len() { if f(&self[i]) { out.push(&self[start..i]); start = i + 1; } }
            out.push(&self[start..]);
            out.into_iter()
        }
        pub fn binary_search_by_key<K: Ord, F: FnMut(&T) -> K>(&self, k: &K, f: F) -> Result<usize, usize> { self.binary_search_by(|x| f(x).cmp(k)) }
    }
    fn rotate_<T>(v: &mut [T], n: usize) { luau!("rt.rotate($v, $n)") }
    impl<T, const N: usize> [T; N] {
        pub fn map<U, F: FnMut(T) -> U>(self, f: F) -> [U; N] { luau!("rt.map_list($self, $f:slot)") }
        pub fn as_slice(&self) -> &[T] { self }
    }
    impl<T> [T] {
        pub fn rotate_left(&mut self, n: usize) { assert!(n <= self.len(), "assertion failed: mid <= self.len()"); rotate_(self, n) }
        pub fn rotate_right(&mut self, n: usize) { assert!(n <= self.len(), "assertion failed: k <= self.len()"); rotate_(self, self.len() - n) }
        pub fn len(&self) -> usize { luau!("#$self") }
        pub fn is_empty(&self) -> bool { luau!("#$self == 0") }
        pub fn first(&self) -> Option<&T> { luau!("$self[1]") }
        pub fn last(&self) -> Option<&T> { luau!("rt.last($self)") }
        pub fn first_mut(&mut self) -> Option<&mut T> { self.get_mut(0) }
        pub fn last_mut(&mut self) -> Option<&mut T> { if self.is_empty() { None } else { Some(&mut self[self.len() - 1]) } }
        pub fn get<I: __SliceIndex<T>>(&self, i: I) -> Option<&I::Output> { i.__get(self) }
        pub fn get_mut(&mut self, i: usize) -> Option<&mut T> { if i < self.len() { Some(&mut self[i]) } else { None } }
        pub fn iter(&self) -> Iter<&T> { luau!("rt.iter($self)") }
        pub fn iter_mut(&mut self) -> Iter<&mut T> { indexed_(self.len(), move |i| &mut self[i]) }
        pub fn swap(&mut self, a: usize, b: usize) { luau!("rt.vec_swap($self, $a, $b)") }
        pub fn reverse(&mut self) { luau!("rt.vec_reverse($self)") }
        pub fn sort_by<F: FnMut(&T, &T) -> Ordering>(&mut self, f: F) { sort_by_(self, f) }
        pub fn sort_unstable_by<F: FnMut(&T, &T) -> Ordering>(&mut self, f: F) { sort_by_(self, f) }
        pub fn sort_by_key<K: Ord, F: FnMut(&T) -> K>(&mut self, f: F) { sort_by_(self, move |a, b| f(a).cmp(&f(b))) }
        pub fn sort_unstable_by_key<K: Ord, F: FnMut(&T) -> K>(&mut self, f: F) { sort_by_(self, move |a, b| f(a).cmp(&f(b))) }
        pub fn split_at(&self, i: usize) -> (&[T], &[T]) { (&self[..i], &self[i..]) }
        pub fn split_first(&self) -> Option<(&T, &[T])> { if self.is_empty() { None } else { Some((&self[0], &self[1..])) } }
        pub fn split_last(&self) -> Option<(&T, &[T])> {
            if self.is_empty() { None } else { Some((&self[self.len() - 1], &self[..self.len() - 1])) }
        }
        pub fn chunks(&self, n: usize) -> Iter<&[T]> {
            assert!(n != 0, "chunk size must be non-zero");
            let count = self.len().div_ceil(n);
            indexed_(count, move |i| &self[i * n..(i * n + n).min(self.len())])
        }
        pub fn windows(&self, n: usize) -> Iter<&[T]> {
            assert!(n != 0, "window size must be non-zero");
            let count = (self.len() + 1).saturating_sub(n);
            indexed_(count, move |i| &self[i..i + n])
        }
        pub fn binary_search_by<F: FnMut(&T) -> Ordering>(&self, f: F) -> Result<usize, usize> {
            // The same steps as Rust's, since they decide which of several equals is found.
            let mut size = self.len();
            if size == 0 { return Err(0); }
            let mut base = 0;
            while size > 1 {
                let half = size / 2;
                let mid = base + half;
                if f(&self[mid]) != Ordering::Greater { base = mid; }
                size -= half;
            }
            match f(&self[base]) {
                Ordering::Equal => Ok(base),
                Ordering::Less => Err(base + 1),
                Ordering::Greater => Err(base),
            }
        }
        pub fn partition_point<F: FnMut(&T) -> bool>(&self, f: F) -> usize {
            match self.binary_search_by(|x| if f(x) { Ordering::Less } else { Ordering::Greater }) { Ok(i) => i, Err(i) => i }
        }
    }
    impl<T: Ord> [T] {
        pub fn sort(&mut self) { sort_by_(self, |a, b| a.cmp(b)) }
        pub fn sort_unstable(&mut self) { sort_by_(self, |a, b| a.cmp(b)) }
        pub fn binary_search(&self, x: &T) -> Result<usize, usize> { self.binary_search_by(|y| y.cmp(x)) }
    }
    impl<T: PartialEq> [T] {
        pub fn contains(&self, x: &T) -> bool { for y in self { if *y == *x { return true; } } false }
        pub fn starts_with(&self, o: &[T]) -> bool { self.len() >= o.len() && self[..o.len()] == *o }
        pub fn ends_with(&self, o: &[T]) -> bool { self.len() >= o.len() && self[self.len() - o.len()..] == *o }
    }
    impl<T: Clone> [T] {
        pub fn to_vec(&self) -> Vec<T> { luau!("rt.clone_list($self, $clone(T))") }
        pub fn fill(&mut self, x: T) { for i in 0..self.len() { self[i] = x.clone(); } }
    }
    impl<T: __Concat> [T] { pub fn concat(&self) -> T::Whole { T::__concat(self) } }
    pub trait __Concat { type Whole; fn __concat(all: &[Self]) -> Self::Whole; }
    impl<U: Clone> __Concat for Vec<U> {
        type Whole = Vec<U>;
        fn __concat(all: &[Vec<U>]) -> Vec<U> { let mut out = Vec::new(); for x in all { out.extend_from_slice(x); } out }
    }
    impl<U: Clone> __Concat for &[U] {
        type Whole = Vec<U>;
        fn __concat(all: &[&[U]]) -> Vec<U> { let mut out = Vec::new(); for x in all { out.extend_from_slice(*x); } out }
    }
    impl<U: Clone, const N: usize> __Concat for [U; N] {
        type Whole = Vec<U>;
        fn __concat(all: &[[U; N]]) -> Vec<U> { let mut out = Vec::new(); for x in all { out.extend_from_slice(x); } out }
    }
    impl __Concat for String { type Whole = String; fn __concat(all: &[String]) -> String { luau!("table.concat($all)") } }
    impl __Concat for &str { type Whole = String; fn __concat(all: &[&str]) -> String { luau!("table.concat($all)") } }
    impl<T: AsRef<str>> [T] { pub fn join(&self, sep: &str) -> String { luau!("table.concat($self, $sep)") } }

    pub trait __SliceIndex<T> { type Output; fn __get(self, v: &[T]) -> Option<&Self::Output>; }
    impl<T> __SliceIndex<T> for usize { type Output = T; fn __get(self, v: &[T]) -> Option<&T> { luau!("$v[$self + 1]") } }
    //@each T: Range<usize> RangeInclusive<usize> RangeFrom<usize> RangeTo<usize> RangeToInclusive<usize>
    impl<T> __SliceIndex<T> for __T {
        type Output = [T];
        fn __get(self, v: &[T]) -> Option<&[T]> {
            let lo = self.__lo();
            let hi = self.__hi(v.len());
            if lo <= hi && hi <= v.len() { Some(&v[lo..hi]) } else { None }
        }
    }
    //@end
    use crate::ops::{Range, RangeFrom, RangeInclusive, RangeTo, RangeToInclusive};
}

pub mod slice {
    pub use crate::iter::Iter;
}

pub mod string {
    use crate::ops::__Bounds;
    pub struct String;
    pub trait ToString { fn to_string(&self) -> String; }
    impl<T: crate::fmt::Display> ToString for T { fn to_string(&self) -> String { format!("{}", self) } }
    use crate::ops::__Bounds;
    impl String {
        pub fn new() -> String { luau!("\"\"") }
        pub fn with_capacity(n: usize) -> String { luau!("\"\"") }
        pub fn push_str(&mut self, s: &str) { luau!("set", "$self .. $s", "") }
        pub fn push(&mut self, c: char) { luau!("set", "$self .. $c", "") }
        pub fn clear(&mut self) { luau!("set", "\"\"", "") }
        pub fn pop(&mut self) -> Option<char> {
            let c = self.chars().next_back()?;
            self.truncate(self.len() - c.len_utf8());
            Some(c)
        }
        pub fn truncate(&mut self, n: usize) { if n < self.len() { *self = self[..n].to_string(); } }
        pub fn remove(&mut self, i: usize) -> char {
            let c = self[i..].chars().next().expect("cannot remove a char from the end of a string");
            *self = format!("{}{}", &self[..i], &self[i + c.len_utf8()..]);
            c
        }
        pub fn insert(&mut self, i: usize, c: char) { *self = format!("{}{}{}", &self[..i], c, &self[i..]); }
        pub fn insert_str(&mut self, i: usize, s: &str) { *self = format!("{}{}{}", &self[..i], s, &self[i..]); }
        pub fn as_str(&self) -> &str { luau!("$self") }
        pub fn into_bytes(self) -> Vec<u8> { luau!("rt.bytes($self)") }
        pub fn from_utf8_lossy(v: &[u8]) -> String { luau!("rt.from_utf8_lossy($v)") }
        pub fn reserve(&mut self, n: usize) { luau!("") }
        pub fn split_off(&mut self, at: usize) -> String { let tail = self[at..].to_string(); *self = self[..at].to_string(); tail }
        pub fn replace_range<R: __Bounds>(&mut self, r: R, with: &str) { *self = format!("{}{}{}", &self[..r.__lo()], with, &self[r.__hi(self.len())..]); }
        pub fn drain<R: __Bounds>(&mut self, r: R) -> crate::iter::Iter<char> {
            let (lo, hi) = (r.__lo(), r.__hi(self.len()));
            let out: Vec<char> = self[lo..hi].chars().collect();
            *self = format!("{}{}", &self[..lo], &self[hi..]);
            out.into_iter()
        }
        pub fn make_ascii_uppercase(&mut self) { *self = self.to_ascii_uppercase(); }
        pub fn make_ascii_lowercase(&mut self) { *self = self.to_ascii_lowercase(); }
        pub fn into_boxed_str(self) -> Box<str> { luau!("$self") }
        pub fn retain<F: FnMut(char) -> bool>(&mut self, f: F) {
            let kept: String = self.chars().filter(|c| f(*c)).collect();
            *self = kept;
        }
    }
    impl crate::fmt::Write for String {
        fn write_str(&mut self, s: &str) -> crate::fmt::Result { self.push_str(s); Ok(()) }
    }
}

pub mod str {
    use crate::iter::Iter;
    use crate::ops::__Bounds;
    pub type Chars = Iter<char>;
    pub type CharIndices = Iter<(usize, char)>;
    pub type Split = Iter<&str>;
    pub type SplitWhitespace = Iter<&str>;
    pub type Lines = Iter<&str>;
    pub trait FromStr { type Err; fn from_str(s: &str) -> Result<Self, Self::Err>; }

    /// What text can be searched for: other text, or a test of a character.
    pub struct __Pat;
    pub trait Pattern { fn __pat(self) -> __Pat; }
    impl Pattern for &str { fn __pat(self) -> __Pat { luau!("$self") } }
    impl Pattern for &String { fn __pat(self) -> __Pat { luau!("$self") } }
    impl Pattern for char { fn __pat(self) -> __Pat { luau!("$self") } }
    impl<const N: usize> Pattern for [char; N] { fn __pat(self) -> __Pat { luau!("rt.any_char($self)") } }
    impl Pattern for &[char] { fn __pat(self) -> __Pat { luau!("rt.any_char($self)") } }
    impl<const N: usize> Pattern for &[char; N] { fn __pat(self) -> __Pat { luau!("rt.any_char($self)") } }
    impl<F: FnMut(char) -> bool> Pattern for F { fn __pat(self) -> __Pat { luau!("$self") } }

    fn contains_(s: &str, p: __Pat) -> bool { luau!("rt.str_find($s, $p) ~= nil") }
    fn starts_(s: &str, p: __Pat) -> bool { luau!("rt.str_prefix($s, $p) ~= nil") }
    fn ends_(s: &str, p: __Pat) -> bool { luau!("rt.str_suffix($s, $p) ~= nil") }
    fn find_(s: &str, p: __Pat) -> Option<usize> { luau!("rt.str_index($s, $p)") }
    fn rfind_(s: &str, p: __Pat) -> Option<usize> { luau!("rt.str_rindex($s, $p)") }
    fn split_(s: &str, p: __Pat) -> Iter<&str> { luau!("rt.str_split($s, $p)") }
    fn splitn_(s: &str, n: usize, p: __Pat) -> Iter<&str> { luau!("rt.str_split($s, $p, $n)") }
    fn luau_rsplitn(s: &str, n: usize, p: __Pat) -> Iter<&str> { luau!("rt.str_rsplitn($s, $n, $p)") }
    fn split_inclusive_(s: &str, p: __Pat) -> Iter<&str> { luau!("rt.str_split_inclusive($s, $p)") }
    fn matches_(s: &str, p: __Pat) -> Iter<(usize, &str)> { luau!("rt.str_matches($s, $p)") }
    fn split_end_(s: &str, p: __Pat) -> Iter<&str> { luau!("rt.str_split_end($s, $p)") }
    fn split_once_(s: &str, p: __Pat) -> Option<(&str, &str)> { luau!("rt.str_split_once($s, $p)") }
    fn rsplit_once_(s: &str, p: __Pat) -> Option<(&str, &str)> { luau!("rt.str_rsplit_once($s, $p)") }
    fn replace_(s: &str, p: __Pat, to: &str) -> String { luau!("rt.str_replace($s, $p, $to)") }
    fn replacen_(s: &str, p: __Pat, to: &str, n: usize) -> String { luau!("rt.str_replace($s, $p, $to, $n)") }
    fn strip_prefix_(s: &str, p: __Pat) -> Option<&str> { luau!("rt.str_prefix($s, $p)") }
    fn strip_suffix_(s: &str, p: __Pat) -> Option<&str> { luau!("rt.str_suffix($s, $p)") }
    fn trim_start_(s: &str, p: __Pat) -> &str { luau!("rt.str_trim_start($s, $p)") }
    fn trim_end_(s: &str, p: __Pat) -> &str { luau!("rt.str_trim_end($s, $p)") }
    impl str {
        pub fn len(&self) -> usize { luau!("#$self") }
        pub fn is_empty(&self) -> bool { luau!("$self == \"\"") }
        pub fn chars(&self) -> Iter<char> { luau!("rt.chars($self)") }
        pub fn char_indices(&self) -> Iter<(usize, char)> { luau!("rt.char_indices($self)") }
        pub fn bytes(&self) -> Iter<u8> { luau!("rt.iter(rt.bytes($self))") }
        pub fn as_bytes(&self) -> &[u8] { luau!("rt.bytes($self)") }
        pub fn to_uppercase(&self) -> String { luau!("rt.upper($self)") }
        pub fn to_lowercase(&self) -> String { luau!("rt.lower($self)") }
        pub fn to_ascii_uppercase(&self) -> String { luau!("string.upper($self)") }
        pub fn to_ascii_lowercase(&self) -> String { luau!("string.lower($self)") }
        pub fn eq_ignore_ascii_case(&self, o: &str) -> bool { luau!("string.lower($self) == string.lower($o)") }
        pub fn is_ascii(&self) -> bool { luau!("string.find($self, \"[\\128-\\255]\") == nil") }
        pub fn repeat(&self, n: usize) -> String { luau!("string.rep($self, $n)") }
        pub fn trim(&self) -> &str { luau!("rt.trim($self)") }
        pub fn trim_start(&self) -> &str { luau!("rt.trim_start($self)") }
        pub fn trim_end(&self) -> &str { luau!("rt.trim_end($self)") }
        pub fn trim_matches<P: Pattern>(&self, p: P) -> &str { let p = p.__pat(); trim_end_(trim_start_(self, p), p) }
        pub fn trim_start_matches<P: Pattern>(&self, p: P) -> &str { trim_start_(self, p.__pat()) }
        pub fn trim_end_matches<P: Pattern>(&self, p: P) -> &str { trim_end_(self, p.__pat()) }
        pub fn contains<P: Pattern>(&self, p: P) -> bool { contains_(self, p.__pat()) }
        pub fn starts_with<P: Pattern>(&self, p: P) -> bool { starts_(self, p.__pat()) }
        pub fn ends_with<P: Pattern>(&self, p: P) -> bool { ends_(self, p.__pat()) }
        pub fn find<P: Pattern>(&self, p: P) -> Option<usize> { find_(self, p.__pat()) }
        pub fn rfind<P: Pattern>(&self, p: P) -> Option<usize> { rfind_(self, p.__pat()) }
        pub fn split<P: Pattern>(&self, p: P) -> Iter<&str> { split_(self, p.__pat()) }
        pub fn splitn<P: Pattern>(&self, n: usize, p: P) -> Iter<&str> { splitn_(self, n, p.__pat()) }
        pub fn split_terminator<P: Pattern>(&self, p: P) -> Iter<&str> { split_end_(self, p.__pat()) }
        pub fn split_once<P: Pattern>(&self, p: P) -> Option<(&str, &str)> { split_once_(self, p.__pat()) }
        pub fn rsplit_once<P: Pattern>(&self, p: P) -> Option<(&str, &str)> { rsplit_once_(self, p.__pat()) }
        pub fn rsplit<P: Pattern>(&self, p: P) -> Iter<&str> { split_(self, p.__pat()).rev() }
        pub fn split_inclusive<P: Pattern>(&self, p: P) -> Iter<&str> { split_inclusive_(self, p.__pat()) }
        pub fn match_indices<P: Pattern>(&self, p: P) -> Iter<(usize, &str)> { matches_(self, p.__pat()) }
        pub fn matches<P: Pattern>(&self, p: P) -> Iter<&str> { matches_(self, p.__pat()).map(|(_, s)| s) }
        pub fn split_at_checked(&self, i: usize) -> Option<(&str, &str)> { if self.is_char_boundary(i) { Some(self.split_at(i)) } else { None } }
        pub fn rsplitn<P: Pattern>(&self, n: usize, p: P) -> Iter<&str> { luau_rsplitn(self, n, p.__pat()) }
        pub fn split_ascii_whitespace(&self) -> Iter<&str> { self.split(|c: char| c.is_ascii_whitespace()).filter(|w| !w.is_empty()) }
        pub fn split_whitespace(&self) -> Iter<&str> { luau!("rt.words($self)") }
        pub fn split_at(&self, i: usize) -> (&str, &str) { (&self[..i], &self[i..]) }
        pub fn lines(&self) -> Iter<&str> { luau!("rt.lines($self)") }
        pub fn replace<P: Pattern>(&self, p: P, to: &str) -> String { replace_(self, p.__pat(), to) }
        pub fn replacen<P: Pattern>(&self, p: P, to: &str, n: usize) -> String { replacen_(self, p.__pat(), to, n) }
        pub fn strip_prefix<P: Pattern>(&self, p: P) -> Option<&str> { strip_prefix_(self, p.__pat()) }
        pub fn strip_suffix<P: Pattern>(&self, p: P) -> Option<&str> { strip_suffix_(self, p.__pat()) }
        pub fn is_char_boundary(&self, i: usize) -> bool { luau!("rt.is_boundary($self, $i)") }
        pub fn get<R: __Bounds>(&self, r: R) -> Option<&str> {
            let lo = r.__lo();
            let hi = r.__hi(self.len());
            if lo <= hi && self.is_char_boundary(lo) && self.is_char_boundary(hi) { Some(&self[lo..hi]) } else { None }
        }
        pub fn parse<F: FromStr>(&self) -> Result<F, F::Err> { F::from_str(self) }
        pub fn into_string(self) -> String { luau!("$self") }
    }
    impl FromStr for String { type Err = crate::convert::Infallible; fn from_str(s: &str) -> Result<String, Self::Err> { Ok(s.to_string()) } }
    impl FromStr for bool {
        type Err = ParseBoolError;
        fn from_str(s: &str) -> Result<bool, ParseBoolError> {
            match s { "true" => Ok(true), "false" => Ok(false), _ => Err(ParseBoolError(())) }
        }
    }
    impl FromStr for char {
        type Err = ParseCharError;
        fn from_str(s: &str) -> Result<char, ParseCharError> {
            let mut it = s.chars();
            match (it.next(), it.next()) { (Some(c), None) => Ok(c), (None, _) => Err(ParseCharError { kind: CharErrorKind::EmptyString }), _ => Err(ParseCharError { kind: CharErrorKind::TooManyChars }) }
        }
    }
    #[derive(Clone, PartialEq, Eq)]
    pub struct ParseBoolError(());
    impl crate::fmt::Debug for ParseBoolError { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { f.write_str("ParseBoolError") } }
    impl crate::fmt::Display for ParseBoolError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { f.pad("provided string was not `true` or `false`") }
    }
    impl crate::error::Error for ParseBoolError {}
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ParseCharError { kind: CharErrorKind }
    #[derive(Debug, Clone, PartialEq, Eq)]
    enum CharErrorKind { EmptyString, TooManyChars }
    impl crate::fmt::Display for ParseCharError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.pad(match self.kind { CharErrorKind::EmptyString => "cannot parse char from empty string", _ => "too many characters in string" })
        }
    }
    impl crate::error::Error for ParseCharError {}

    impl char {
        pub fn len_utf8(self) -> usize { luau!("#$self") }
        pub fn is_alphabetic(self) -> bool { luau!("rt.char_is($self, \"^%a$$\")") }
        pub fn is_numeric(self) -> bool { luau!("rt.char_is($self, \"^%d$$\")") }
        pub fn is_alphanumeric(self) -> bool { luau!("rt.char_is($self, \"^%w$$\")") }
        pub fn is_uppercase(self) -> bool { luau!("rt.char_is($self, \"^%u$$\")") }
        pub fn is_lowercase(self) -> bool { luau!("rt.char_is($self, \"^%l$$\")") }
        pub fn is_whitespace(self) -> bool { luau!("rt.is_space($self)") }
        pub fn is_control(self) -> bool { luau!("string.find($self, \"^%c$$\") ~= nil or $self >= \"\\u{80}\" and $self <= \"\\u{9F}\"") }
        pub fn is_ascii(&self) -> bool { luau!("#$self == 1") }
        pub fn is_ascii_alphabetic(&self) -> bool { luau!("string.find($self, \"^%a$$\") ~= nil") }
        pub fn is_ascii_digit(&self) -> bool { luau!("string.find($self, \"^%d$$\") ~= nil") }
        pub fn is_ascii_hexdigit(&self) -> bool { luau!("string.find($self, \"^%x$$\") ~= nil") }
        pub fn is_ascii_alphanumeric(&self) -> bool { luau!("string.find($self, \"^%w$$\") ~= nil") }
        pub fn is_ascii_uppercase(&self) -> bool { luau!("string.find($self, \"^%u$$\") ~= nil") }
        pub fn is_ascii_lowercase(&self) -> bool { luau!("string.find($self, \"^%l$$\") ~= nil") }
        pub fn is_ascii_punctuation(&self) -> bool { luau!("string.find($self, \"^%p$$\") ~= nil") }
        pub fn is_ascii_graphic(&self) -> bool { luau!("string.find($self, \"^[!-~]$$\") ~= nil") }
        pub fn is_ascii_control(&self) -> bool { let n = *self as u32; n < 32 || n == 127 }
        pub fn eq_ignore_ascii_case(&self, o: &char) -> bool { self.to_ascii_lowercase() == o.to_ascii_lowercase() }
        pub fn make_ascii_uppercase(&mut self) { *self = self.to_ascii_uppercase(); }
        pub fn make_ascii_lowercase(&mut self) { *self = self.to_ascii_lowercase(); }
        pub fn is_ascii_whitespace(&self) -> bool { luau!("string.find($self, \"^[ \\t\\n\\r\\f]$$\") ~= nil") }
        pub fn to_ascii_uppercase(&self) -> char { luau!("string.upper($self)") }
        pub fn to_ascii_lowercase(&self) -> char { luau!("string.lower($self)") }
        pub fn to_uppercase(self) -> Iter<char> { luau!("rt.chars(rt.upper($self))") }
        pub fn to_lowercase(self) -> Iter<char> { luau!("rt.chars(rt.lower($self))") }
        pub fn is_digit(self, radix: u32) -> bool { luau!("rt.to_digit($self, $radix) ~= nil") }
        pub fn to_digit(self, radix: u32) -> Option<u32> { luau!("rt.to_digit($self, $radix)") }
        pub fn from_digit(n: u32, radix: u32) -> Option<char> { luau!("rt.from_digit($n, $radix)") }
        pub fn from_u32(n: u32) -> Option<char> { luau!("rt.char_from($n)") }
    }
}

pub mod num {
    pub trait __Int { fn __as_f64(&self) -> f64; }
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct CharTryFromError(());
    impl crate::fmt::Display for CharTryFromError { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { f.pad("converted integer out of range for `char`") } }
    impl crate::error::Error for CharTryFromError {}
    impl TryFrom<u32> for char { type Error = CharTryFromError; fn try_from(n: u32) -> Result<char, CharTryFromError> { char::from_u32(n).ok_or(CharTryFromError(())) } }
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct TryFromCharError(());
    impl crate::fmt::Display for TryFromCharError { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { f.pad("unicode code point out of range") } }
    impl crate::error::Error for TryFromCharError {}
    impl TryFrom<char> for u8 { type Error = TryFromCharError; fn try_from(c: char) -> Result<u8, TryFromCharError> { if c as u32 <= 255 { Ok(c as u8) } else { Err(TryFromCharError(())) } } }
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct TryFromIntError(IntErrorKind);
    impl crate::fmt::Display for TryFromIntError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::Display::fmt(&ParseIntError { kind: self.0.clone() }, f) }
    }
    impl crate::error::Error for TryFromIntError {}
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum IntErrorKind { Empty, InvalidDigit, PosOverflow, NegOverflow, Zero }
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ParseIntError { kind: IntErrorKind }
    impl ParseIntError { pub fn kind(&self) -> &IntErrorKind { &self.kind } }
    impl crate::fmt::Display for ParseIntError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.pad(match self.kind {
                IntErrorKind::Empty => "cannot parse integer from empty string",
                IntErrorKind::InvalidDigit => "invalid digit found in string",
                IntErrorKind::PosOverflow => "number too large to fit in target type",
                IntErrorKind::NegOverflow => "number too small to fit in target type",
                IntErrorKind::Zero => "number would be zero for non-zero type",
            })
        }
    }
    impl crate::error::Error for ParseIntError {}
    #[derive(Debug, Clone, PartialEq, Eq)]
    enum FloatErrorKind { Empty, Invalid }
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ParseFloatError { kind: FloatErrorKind }
    impl crate::fmt::Display for ParseFloatError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.pad(match self.kind { FloatErrorKind::Empty => "cannot parse float from empty string", _ => "invalid float literal" })
        }
    }
    impl crate::error::Error for ParseFloatError {}
    fn parse_int_(s: &str, radix: u32, lo: f64, hi: f64, wide: bool) -> (Option<f64>, i32) { luau!("rt.parse_int($s, $radix, $lo, $hi, $wide)") }
    fn parse_float_(s: &str) -> Option<f64> { luau!("rt.parse_float($s)") }

    //@each T: i8 i16 i32 i64 isize u8 u16 u32 u64 usize
    impl __Int for __T {
        fn __as_f64(&self) -> f64 { luau!("$self") }
    }
    impl __T {
        pub const __LO: f64 = __MIN.0;
        pub const __HI: f64 = __MAX.0;
        pub const BITS: u32 = __BITS;
        pub fn from_str_radix(s: &str, radix: u32) -> Result<__T, ParseIntError> {
            let (value, why): (Option<f64>, i32) = parse_int_(s, radix, __T::__LO, __T::__HI, __BITS == 64);
            match value {
                Some(x) => Ok(x as __T),
                None => Err(ParseIntError {
                    kind: match why {
                        0 => IntErrorKind::Empty,
                        1 => IntErrorKind::InvalidDigit,
                        2 => IntErrorKind::PosOverflow,
                        _ => IntErrorKind::NegOverflow,
                    },
                }),
            }
        }
        pub fn checked_rem(self, o: __T) -> Option<__T> { if o == 0 { None } else { Some(self % o) } }
        pub fn checked_rem_euclid(self, o: __T) -> Option<__T> { if o == 0 { None } else { Some(self.rem_euclid(o)) } }
        pub fn checked_ilog2(self) -> Option<u32> { if self > 0 { Some(self.ilog2()) } else { None } }
        pub fn checked_ilog10(self) -> Option<u32> { if self > 0 { Some(self.ilog10()) } else { None } }
        pub fn pow(self, n: u32) -> __T {
            let mut out: __T = 1;
            for _ in 0..n { out *= self; }
            out
        }
        pub fn checked_pow(self, n: u32) -> Option<__T> {
            let mut out: __T = 1;
            for _ in 0..n { out = out.checked_mul(self)?; }
            Some(out)
        }
        pub fn saturating_pow(self, n: u32) -> __T {
            let mut out: __T = 1;
            for _ in 0..n { out = out.saturating_mul(self); }
            out
        }
        pub fn isqrt(self) -> __T { luau!("math.floor(math.sqrt($self))") }
    }
    impl crate::str::FromStr for __T {
        type Err = ParseIntError;
        fn from_str(s: &str) -> Result<__T, ParseIntError> { __T::from_str_radix(s, 10) }
    }
    //@end
    //@each T: i8 i16 i32 u8 u16 u32
    impl __T {
        pub const MIN: __T = __MIN;
        pub const MAX: __T = __MAX;
        pub fn checked_add(self, o: __T) -> Option<__T> { luau!("rt.checked($self + $o, __MIN, __MAX)") }
        pub fn checked_sub(self, o: __T) -> Option<__T> { luau!("rt.checked($self - $o, __MIN, __MAX)") }
        pub fn checked_mul(self, o: __T) -> Option<__T> { luau!("rt.checked($self * $o + 0, __MIN, __MAX)") }
        pub fn saturating_add(self, o: __T) -> __T { luau!("math.clamp($self + $o, __MIN, __MAX)") }
        pub fn saturating_sub(self, o: __T) -> __T { luau!("math.clamp($self - $o, __MIN, __MAX)") }
        pub fn saturating_mul(self, o: __T) -> __T { luau!("math.clamp($self * $o + 0, __MIN, __MAX)") }
        pub fn wrapping_add(self, o: __T) -> __T { luau!("rt.wrap($self + $o, __BITS, __SIGNED)") }
        pub fn wrapping_sub(self, o: __T) -> __T { luau!("rt.wrap($self - $o, __BITS, __SIGNED)") }
        pub fn wrapping_mul(self, o: __T) -> __T { luau!("rt.wrapping_mul($self, $o, __BITS, __SIGNED)") }
        pub fn overflowing_add(self, o: __T) -> (__T, bool) { (self.wrapping_add(o), self.checked_add(o).is_none()) }
        pub fn overflowing_sub(self, o: __T) -> (__T, bool) { (self.wrapping_sub(o), self.checked_sub(o).is_none()) }
        pub fn overflowing_mul(self, o: __T) -> (__T, bool) { (self.wrapping_mul(o), self.checked_mul(o).is_none()) }
        pub fn count_zeros(self) -> u32 { __BITS - self.count_ones() }
        pub fn leading_ones(self) -> u32 { (!self).leading_zeros() }
        pub fn trailing_ones(self) -> u32 { (!self).trailing_zeros() }
        pub fn wrapping_shl(self, n: u32) -> __T { self << (n % __BITS) }
        pub fn wrapping_shr(self, n: u32) -> __T { self >> (n % __BITS) }
        pub fn checked_shl(self, n: u32) -> Option<__T> { if n < __BITS { Some(self << n) } else { None } }
        pub fn checked_shr(self, n: u32) -> Option<__T> { if n < __BITS { Some(self >> n) } else { None } }
        pub fn reverse_bits(self) -> __T {
            let mut out: __T = 0;
            for i in 0..__BITS { if self >> i & 1 != 0 { out |= 1 << (__BITS - 1 - i); } }
            out
        }
        pub fn wrapping_pow(self, n: u32) -> __T { let mut out: __T = 1; for _ in 0..n { out = out.wrapping_mul(self); } out }
        pub fn to_be_bytes(self) -> [u8; __BYTES] { let mut out = self.to_le_bytes(); out.reverse(); out }
        pub fn to_le_bytes(self) -> [u8; __BYTES] { crate::array::from_fn(|i| (self >> (8 * i as u32)) as u8) }
        pub fn swap_bytes(self) -> __T { __T::from_le_bytes(self.to_be_bytes()) }
        pub fn from_be_bytes(mut all: [u8; __BYTES]) -> __T { all.reverse(); __T::from_le_bytes(all) }
        pub fn from_le_bytes(all: [u8; __BYTES]) -> __T {
            let mut out: __T = 0;
            for i in 0..__BYTES { out |= (all[i] as __T).wrapping_shl(8 * i as u32); }
            out
        }
        pub fn count_ones(self) -> u32 { luau!("rt.count_ones($self, __BITS)") }
        pub fn leading_zeros(self) -> u32 { luau!("rt.leading_zeros($self, __BITS)") }
        pub fn trailing_zeros(self) -> u32 { luau!("rt.trailing_zeros($self, __BITS)") }
        pub fn rotate_left(self, n: u32) -> __T {
            let n = n % __BITS;
            if n == 0 { self } else { (self << n) | luau_logical_shift_(self, __BITS - n) }
        }
        pub fn rotate_right(self, n: u32) -> __T { self.rotate_left(__BITS - n % __BITS) }
    }
    //@end
    //@each T: u64 usize
    impl __T {
        pub const MIN: __T = 0;
        pub fn checked_add(self, o: __T) -> Option<__T> { luau!("rt.checked_unsigned($self + $o)") }
        pub fn checked_sub(self, o: __T) -> Option<__T> { luau!("rt.checked_unsigned($self - $o)") }
        pub fn checked_mul(self, o: __T) -> Option<__T> { luau!("rt.checked_unsigned($self * $o)") }
        pub fn saturating_add(self, o: __T) -> __T { luau!("rt.exact($self + $o)") }
        pub fn saturating_sub(self, o: __T) -> __T { luau!("math.max($self - $o, 0)") }
        pub fn saturating_mul(self, o: __T) -> __T { luau!("rt.exact($self * $o)") }
        pub fn wrapping_add(self, o: __T) -> __T { luau!("rt.exact_unsigned($self + $o)") }
        pub fn wrapping_sub(self, o: __T) -> __T { luau!("rt.exact_unsigned($self - $o)") }
    }
    //@end
    //@each T: i64 isize
    impl __T {
        pub fn checked_add(self, o: __T) -> Option<__T> { luau!("rt.exact($self + $o)") }
        pub fn checked_sub(self, o: __T) -> Option<__T> { luau!("rt.exact($self - $o)") }
        pub fn checked_mul(self, o: __T) -> Option<__T> { luau!("rt.exact($self * $o + 0)") }
        pub fn saturating_add(self, o: __T) -> __T { luau!("rt.exact($self + $o)") }
        pub fn saturating_sub(self, o: __T) -> __T { luau!("rt.exact($self - $o)") }
        pub fn saturating_mul(self, o: __T) -> __T { luau!("rt.exact($self * $o + 0)") }
        pub fn wrapping_add(self, o: __T) -> __T { luau!("rt.exact($self + $o)") }
        pub fn wrapping_sub(self, o: __T) -> __T { luau!("rt.exact($self - $o)") }
    }
    //@end
    //@each T: i8 i16 i32 i64 isize
    impl __T {
        pub fn abs(self) -> __T { if self < 0 { -self } else { self } }
        pub fn signum(self) -> __T { luau!("math.sign($self)") }
        pub fn is_positive(self) -> bool { self > 0 }
        pub fn is_negative(self) -> bool { self < 0 }
        pub fn unsigned_abs(self) -> __U { luau!("math.abs($self)") }
        pub fn ilog2(self) -> u32 { self.ilog(2) }
        pub fn ilog10(self) -> u32 { self.ilog(10) }
        pub fn ilog(self, base: __T) -> u32 {
            if self <= 0 { panic!("argument of integer logarithm must be positive") }
            let mut n = 0;
            let mut x = self;
            while x >= base { x /= base; n += 1; }
            n
        }
        pub fn abs_diff(self, o: __T) -> __U { luau!("rt.exact(math.abs($self - $o))") }
        pub fn rem_euclid(self, o: __T) -> __T { luau!("rt.rem_euclid($self, $o)") }
        pub fn div_euclid(self, o: __T) -> __T {
            let q = self / o;
            if self % o < 0 { if o > 0 { q - 1 } else { q + 1 } } else { q }
        }
    }
    //@end
    //@each T: i8 i16 i32
    impl __T {
        pub fn checked_div(self, o: __T) -> Option<__T> { if o == 0 || (o == -1 && self == __T::MIN) { None } else { Some(self / o) } }
        pub fn checked_neg(self) -> Option<__T> { if self == __T::MIN { None } else { Some(-self) } }
        pub fn checked_abs(self) -> Option<__T> { if self == __T::MIN { None } else { Some(self.abs()) } }
        pub fn saturating_neg(self) -> __T { if self == __T::MIN { __T::MAX } else { -self } }
        pub fn saturating_abs(self) -> __T { if self == __T::MIN { __T::MAX } else { self.abs() } }
        pub fn wrapping_div(self, o: __T) -> __T { if o == -1 { self.wrapping_neg() } else { self / o } }
        pub fn wrapping_rem(self, o: __T) -> __T { if o == -1 { 0 } else { self % o } }
        pub fn checked_div_euclid(self, o: __T) -> Option<__T> { if o == 0 || o == -1 && self == __T::MIN { None } else { Some(self.div_euclid(o)) } }
        pub fn wrapping_neg(self) -> __T { if self == __T::MIN { self } else { -self } }
        pub fn wrapping_abs(self) -> __T { if self == __T::MIN { self } else { self.abs() } }
    }
    //@end
    //@each T: i64 isize u8 u16 u32 u64 usize
    impl __T {
        pub fn checked_div(self, o: __T) -> Option<__T> { if o == 0 { None } else { Some(self / o) } }
    }
    //@end
    //@each T: u8 u16 u32 u64 usize
    impl __T {
        pub fn ilog2(self) -> u32 { self.ilog(2) }
        pub fn ilog10(self) -> u32 { self.ilog(10) }
        pub fn ilog(self, base: __T) -> u32 {
            if self <= 0 { panic!("argument of integer logarithm must be positive") }
            let mut n = 0;
            let mut x = self;
            while x >= base { x /= base; n += 1; }
            n
        }
        pub fn abs_diff(self, o: __T) -> __T { luau!("math.abs($self - $o)") }
        pub fn rem_euclid(self, o: __T) -> __T { self % o }
        pub fn div_euclid(self, o: __T) -> __T { self / o }
        pub fn is_multiple_of(self, o: __T) -> bool { if o == 0 { self == 0 } else { self % o == 0 } }
        pub fn midpoint(self, o: __T) -> __T { luau!("($self + $o) // 2") }
        pub fn checked_next_multiple_of(self, o: __T) -> Option<__T> { if o == 0 { None } else { let r = self % o; if r == 0 { Some(self) } else { self.checked_add(o - r) } } }
        pub fn div_ceil(self, o: __T) -> __T { let q = self / o; if self % o == 0 { q } else { q + 1 } }
        pub fn is_power_of_two(self) -> bool { luau!("(math.frexp($self)) == 0.5") }
        pub fn next_power_of_two(self) -> __T { let mut p: __T = 1; while p < self { p += p; } p }
        pub fn next_multiple_of(self, o: __T) -> __T { let r = self % o; if r == 0 { self } else { self + (o - r) } }
    }
    //@end
    impl u8 {
        pub fn is_ascii_digit(&self) -> bool { (*self as char).is_ascii_digit() }
        pub fn is_ascii_alphabetic(&self) -> bool { (*self as char).is_ascii_alphabetic() }
        pub fn is_ascii_alphanumeric(&self) -> bool { (*self as char).is_ascii_alphanumeric() }
        pub fn is_ascii_whitespace(&self) -> bool { (*self as char).is_ascii_whitespace() }
    }
    fn luau_logical_shift_<T>(x: T, n: u32) -> T { luau!("$x % 2 ^ $bits(T) // 2 ^ $n") }
    //@each T: f32 f64
    impl crate::str::FromStr for __T {
        type Err = ParseFloatError;
        fn from_str(s: &str) -> Result<__T, ParseFloatError> {
            match parse_float_(s) {
                Some(x) => Ok(x as __T),
                None => Err(ParseFloatError { kind: if s.is_empty() { FloatErrorKind::Empty } else { FloatErrorKind::Invalid } }),
            }
        }
    }
    impl __T {
        pub const INFINITY: __T = 1.0 / 0.0;
        pub const NEG_INFINITY: __T = -1.0 / 0.0;
        pub const NAN: __T = 0.0 / 0.0;
        pub fn sqrt(self) -> __T { luau!("$round(math.sqrt($self))") }
        pub fn abs(self) -> __T { luau!("math.abs($self)") }
        pub fn floor(self) -> __T { luau!("rt.floor($self)") }
        pub fn ceil(self) -> __T { luau!("rt.ceil($self)") }
        pub fn round(self) -> __T { luau!("rt.round($self)") }
        pub fn trunc(self) -> __T { luau!("rt.trunc_f($self)") }
        pub fn fract(self) -> __T { self - self.trunc() }
        pub fn sin(self) -> __T { luau!("$round(math.sin($self))") }
        pub fn cos(self) -> __T { luau!("$round(math.cos($self))") }
        pub fn tan(self) -> __T { luau!("$round(math.tan($self))") }
        pub fn asin(self) -> __T { luau!("$round(math.asin($self))") }
        pub fn acos(self) -> __T { luau!("$round(math.acos($self))") }
        pub fn atan(self) -> __T { luau!("$round(math.atan($self))") }
        pub fn atan2(self, x: __T) -> __T { luau!("$round(math.atan2($self, $x))") }
        pub fn sin_cos(self) -> (__T, __T) { (self.sin(), self.cos()) }
        pub fn exp(self) -> __T { luau!("$round(math.exp($self))") }
        pub fn ln(self) -> __T { luau!("$round(math.log($self))") }
        pub fn log10(self) -> __T { luau!("$round(math.log10($self))") }
        pub fn log2(self) -> __T { luau!("$round(math.log($self, 2))") }
        pub fn log(self, base: __T) -> __T { self.ln() / base.ln() }
        pub fn powi(self, n: i32) -> __T { luau!("$round($self ^ $n)") }
        pub fn powf(self, n: __T) -> __T { luau!("$round($self ^ $n)") }
        pub fn sinh(self) -> __T { luau!("$round(math.sinh($self))") }
        pub fn exp2(self) -> __T { luau!("$round(2 ^ $self)") }
        pub fn exp_m1(self) -> __T {
            let e = self.exp();
            if e == 1.0 { self } else if e - 1.0 == -1.0 || e == __T::INFINITY { e - 1.0 } else { (e - 1.0) * self / e.ln() }
        }
        pub fn ln_1p(self) -> __T { let x = 1.0 + self; if x == 1.0 || x == __T::INFINITY { self } else { x.ln() * self / (x - 1.0) } }
        pub fn asinh(self) -> __T {
            let x = self.abs();
            (x + x / ((1.0 as __T).hypot(1.0 / x) + 1.0 / x)).ln_1p().copysign(self)
        }
        pub fn acosh(self) -> __T { if self < 1.0 { __T::NAN } else { (self + (self - 1.0).sqrt() * (self + 1.0).sqrt()).ln() } }
        pub fn atanh(self) -> __T { 0.5 * (2.0 * self / (1.0 - self)).ln_1p() }
        pub fn is_normal(self) -> bool { self.is_finite() && self.abs() >= __T::MIN_POSITIVE }
        pub fn cosh(self) -> __T { luau!("$round(math.cosh($self))") }
        pub fn tanh(self) -> __T { luau!("$round(math.tanh($self))") }
        pub fn cbrt(self) -> __T { luau!("$round(rt.cbrt($self))") }
        pub fn div_euclid(self, o: __T) -> __T { let q = (self / o).trunc(); if self % o < 0.0 { if o > 0.0 { q - 1.0 } else { q + 1.0 } } else { q } }
        pub fn round_ties_even(self) -> __T {
            let r = self.round();
            if (self - self.trunc()).abs() == 0.5 && r % 2.0 != 0.0 { r - self.signum() } else { r }
        }
        pub fn hypot(self, o: __T) -> __T { luau!("$round(math.sqrt($self * $self + $o * $o))") }
        pub fn min(self, o: __T) -> __T { luau!("rt.min($self, $o)") }
        pub fn max(self, o: __T) -> __T { luau!("rt.max($self, $o)") }
        pub fn clamp(self, lo: __T, hi: __T) -> __T {
            assert!(lo <= hi, "min > max, or either was NaN. min = {:?}, max = {:?}", lo, hi);
            if self < lo { lo } else if self > hi { hi } else { self }
        }
        pub fn signum(self) -> __T { if self.is_nan() { self } else if self.is_sign_negative() { -1.0 } else { 1.0 } }
        pub fn copysign(self, s: __T) -> __T { if s.is_sign_negative() { -self.abs() } else { self.abs() } }
        pub fn mul_add(self, a: __T, b: __T) -> __T { self * a + b }
        pub fn rem_euclid(self, o: __T) -> __T { let r = self % o; if r < 0.0 { r + o.abs() } else { r } }
        pub fn to_radians(self) -> __T { luau!("$round($self * 0.017453292519943295)") }
        pub fn to_degrees(self) -> __T { luau!("$round($self * 57.29577951308232)") }
        pub fn recip(self) -> __T { 1.0 / self }
        pub fn is_nan(self) -> bool { self != self }
        pub fn is_finite(self) -> bool { luau!("$self - $self == 0") }
        pub fn is_infinite(self) -> bool { luau!("math.abs($self) == math.huge") }
        pub fn is_sign_negative(self) -> bool { luau!("$self < 0 or 1 / $self < 0") }
        pub fn is_sign_positive(self) -> bool { !self.is_sign_negative() }
        pub fn total_cmp(&self, o: &__T) -> crate::cmp::Ordering { luau!("rt.total_cmp($self, $o)") }
    }
    //@end
    impl f64 {
        pub const MAX: f64 = 1.7976931348623157e308;
        pub const MIN: f64 = -1.7976931348623157e308;
        pub const MIN_POSITIVE: f64 = 2.2250738585072014e-308;
        pub const EPSILON: f64 = 2.220446049250313e-16;
    }
    impl f32 {
        pub const MAX: f32 = 3.40282347e+38;
        pub const MIN_POSITIVE: f32 = 1.17549435e-38;
        pub const MIN: f32 = -3.40282347e+38;
        pub const EPSILON: f32 = 1.19209290e-07;
    }
    impl bool {
        pub fn then<T, F: FnOnce() -> T>(self, f: F) -> Option<T> { if self { Some(f()) } else { None } }
        pub fn then_some<T>(self, x: T) -> Option<T> { if self { Some(x) } else { None } }
    }
}

//@each T: f32 f64
pub mod __T {
    pub mod consts {
        pub const PI: __T = 3.14159265358979323846264338327950288;
        pub const TAU: __T = 6.28318530717958647692528676655900577;
        pub const E: __T = 2.71828182845904523536028747135266250;
        pub const SQRT_2: __T = 1.41421356237309504880168872420969808;
        pub const LN_2: __T = 0.693147180559945309417232121458176568;
        pub const LN_10: __T = 2.30258509299404568401799145468436421;
        pub const FRAC_PI_2: __T = 1.57079632679489661923132169163975144;
        pub const FRAC_PI_3: __T = 1.04719755119659774615421446109316763;
        pub const FRAC_PI_4: __T = 0.785398163397448309615660845819875721;
        pub const FRAC_PI_6: __T = 0.52359877559829887307710723054658381;
        pub const FRAC_PI_8: __T = 0.39269908169872415480783042290993786;
    }
}
//@end

pub mod fmt {
    pub struct Error;
    pub type Result = crate::result::Result<(), Error>;
    impl Debug for Error { fn fmt(&self, f: &mut Formatter) -> Result { f.write_str("Error") } }
    impl Display for Error { fn fmt(&self, f: &mut Formatter) -> Result { f.pad("an error occurred when formatting an argument") } }
    pub trait Write { fn write_str(&mut self, s: &str) -> Result; fn write_char(&mut self, c: char) -> Result { self.write_str(&c.to_string()) } }
    pub trait Display { fn fmt(&self, f: &mut Formatter) -> Result; }
    pub trait Debug { fn fmt(&self, f: &mut Formatter) -> Result; }
    pub trait LowerHex { fn fmt(&self, f: &mut Formatter) -> Result; }
    pub trait UpperHex { fn fmt(&self, f: &mut Formatter) -> Result; }
    pub trait Binary { fn fmt(&self, f: &mut Formatter) -> Result; }
    pub trait Octal { fn fmt(&self, f: &mut Formatter) -> Result; }

    pub struct Formatter(());
    impl Formatter {
        pub fn write_str(&mut self, s: &str) -> Result { luau!("rt.write($self, $s)") }
        pub fn write_char(&mut self, c: char) -> Result { luau!("rt.write($self, $c)") }
        pub fn pad(&mut self, s: &str) -> Result { luau!("rt.pad($self, $s)") }
        pub fn alternate(&self) -> bool { luau!("$self.alt == true") }
        pub fn width(&self) -> Option<usize> { luau!("$self.width") }
        pub fn precision(&self) -> Option<usize> { luau!("$self.precision") }
        pub fn debug_struct(&mut self, name: &str) -> DebugStruct { luau!("rt.debug_struct($self, $name)") }
        pub fn debug_tuple(&mut self, name: &str) -> DebugTuple { luau!("rt.debug_tuple($self, $name)") }
        pub fn debug_list(&mut self) -> DebugList { luau!("rt.debug_list($self, \"[\", \"]\")") }
        pub fn debug_set(&mut self) -> DebugList { luau!("rt.debug_list($self, \"{\", \"}\")") }
        pub fn debug_map(&mut self) -> DebugMap { luau!("rt.debug_list($self, \"{\", \"}\")") }
    }
    pub struct DebugStruct;
    pub struct DebugTuple;
    pub struct DebugList;
    pub struct DebugMap;
    impl DebugStruct {
        pub fn field<T: Debug>(self, name: &str, x: &T) -> DebugStruct { luau!("rt.debug_field($self, $x, $fn(Debug::fmt, T), $name)") }
        pub fn finish(self) -> Result { luau!("rt.debug_finish($self)") }
    }
    impl DebugTuple {
        pub fn field<T: Debug>(self, x: &T) -> DebugTuple { luau!("rt.debug_field($self, $x, $fn(Debug::fmt, T))") }
        pub fn finish(self) -> Result { luau!("rt.debug_finish($self)") }
    }
    impl DebugList {
        pub fn entry<T: Debug>(self, x: &T) -> DebugList { luau!("rt.debug_field($self, $x, $fn(Debug::fmt, T))") }
        pub fn entries<T: Debug, I: IntoIterator<Item = T>>(self, all: I) -> DebugList {
            let mut out = self;
            for x in all { out = out.entry(&x); }
            out
        }
        pub fn finish(self) -> Result { luau!("rt.debug_finish($self)") }
    }
    impl DebugMap {
        pub fn entry<K: Debug, V: Debug>(self, k: &K, v: &V) -> DebugMap {
            luau!("rt.debug_entry($self, $k, $fn(Debug::fmt, K), $v, $fn(Debug::fmt, V))")
        }
        pub fn entries<K: Debug, V: Debug, I: IntoIterator<Item = (K, V)>>(self, all: I) -> DebugMap {
            let mut out = self;
            for (k, v) in all { out = out.entry(&k, &v); }
            out
        }
        pub fn finish(self) -> Result { luau!("rt.debug_finish($self)") }
    }

    //@each T: i8 i16 i32 i64 isize u8 u16 u32 u64 usize
    impl Display for __T { fn fmt(&self, f: &mut Formatter) -> Result { luau!("rt.fmt_int($f, $self)") } }
    impl Debug for __T { fn fmt(&self, f: &mut Formatter) -> Result { luau!("rt.fmt_int($f, $self)") } }
    impl LowerHex for __T { fn fmt(&self, f: &mut Formatter) -> Result { luau!("rt.fmt_radix($f, $self, 16, \"0x\", $bits(Self))") } }
    impl UpperHex for __T { fn fmt(&self, f: &mut Formatter) -> Result { luau!("rt.fmt_radix($f, $self, 16, \"0x\", $bits(Self), true)") } }
    impl Binary for __T { fn fmt(&self, f: &mut Formatter) -> Result { luau!("rt.fmt_radix($f, $self, 2, \"0b\", $bits(Self))") } }
    impl Octal for __T { fn fmt(&self, f: &mut Formatter) -> Result { luau!("rt.fmt_radix($f, $self, 8, \"0o\", $bits(Self))") } }
    //@end
    impl Display for f64 { fn fmt(&self, f: &mut Formatter) -> Result { luau!("rt.fmt_float($f, $self)") } }
    impl Debug for f64 { fn fmt(&self, f: &mut Formatter) -> Result { luau!("rt.fmt_float($f, $self, true)") } }
    impl Display for f32 { fn fmt(&self, f: &mut Formatter) -> Result { luau!("rt.fmt_float($f, $self, false, true)") } }
    impl Debug for f32 { fn fmt(&self, f: &mut Formatter) -> Result { luau!("rt.fmt_float($f, $self, true, true)") } }
    impl Display for bool { fn fmt(&self, f: &mut Formatter) -> Result { luau!("rt.pad($f, tostring($self))") } }
    impl Debug for bool { fn fmt(&self, f: &mut Formatter) -> Result { luau!("rt.pad($f, tostring($self))") } }
    impl Display for str { fn fmt(&self, f: &mut Formatter) -> Result { f.pad(self) } }
    impl Display for String { fn fmt(&self, f: &mut Formatter) -> Result { f.pad(self) } }
    impl Display for char { fn fmt(&self, f: &mut Formatter) -> Result { luau!("rt.pad($f, $self)") } }
    impl Debug for str { fn fmt(&self, f: &mut Formatter) -> Result { luau!("rt.write($f, rt.quote($self, '\"'))") } }
    impl Debug for String { fn fmt(&self, f: &mut Formatter) -> Result { luau!("rt.write($f, rt.quote($self, '\"'))") } }
    impl Debug for char { fn fmt(&self, f: &mut Formatter) -> Result { luau!("rt.write($f, rt.quote($self, \"'\"))") } }
    impl Display for crate::iter::Iter<char> { fn fmt(&self, f: &mut Formatter) -> Result { let s: String = self.clone().collect(); f.write_str(&s) } }
    impl Debug for () { fn fmt(&self, f: &mut Formatter) -> Result { f.pad("()") } }
    impl Debug for ! { fn fmt(&self, f: &mut Formatter) -> Result { f.pad("!") } }
    impl<T: Display> Display for &T { fn fmt(&self, f: &mut Formatter) -> Result { T::fmt(*self, f) } }
    impl<T: Debug> Debug for &T { fn fmt(&self, f: &mut Formatter) -> Result { T::fmt(*self, f) } }
    impl<T: Display> Display for &mut T { fn fmt(&self, f: &mut Formatter) -> Result { T::fmt(&**self, f) } }
    impl<T: Debug> Debug for &mut T { fn fmt(&self, f: &mut Formatter) -> Result { T::fmt(&**self, f) } }
    impl<T: Display> Display for Box<T> { fn fmt(&self, f: &mut Formatter) -> Result { T::fmt(&**self, f) } }
    impl<T: Debug> Debug for Box<T> { fn fmt(&self, f: &mut Formatter) -> Result { T::fmt(&**self, f) } }
    impl<T: Display> Display for crate::rc::Rc<T> { fn fmt(&self, f: &mut Formatter) -> Result { T::fmt(&**self, f) } }
    impl<T: Debug> Debug for crate::rc::Rc<T> { fn fmt(&self, f: &mut Formatter) -> Result { T::fmt(&**self, f) } }
    impl<T: Debug> Debug for crate::cell::RefCell<T> {
        fn fmt(&self, f: &mut Formatter) -> Result { f.debug_struct("RefCell").field("value", self.borrow()).finish() }
    }
    impl<T: Copy + Debug> Debug for crate::cell::Cell<T> {
        fn fmt(&self, f: &mut Formatter) -> Result { f.debug_struct("Cell").field("value", &self.get()).finish() }
    }
    impl<T: Debug> Debug for Option<T> {
        fn fmt(&self, f: &mut Formatter) -> Result { match self { Some(x) => f.debug_tuple("Some").field(x).finish(), None => f.write_str("None") } }
    }
    impl<T: Debug, E: Debug> Debug for crate::result::Result<T, E> {
        fn fmt(&self, f: &mut Formatter) -> Result {
            match self { Ok(x) => f.debug_tuple("Ok").field(x).finish(), Err(e) => f.debug_tuple("Err").field(e).finish() }
        }
    }
    impl<T: Debug> Debug for Vec<T> { fn fmt(&self, f: &mut Formatter) -> Result { f.debug_list().entries(self.iter()).finish() } }
    impl<T: Debug> Debug for [T] { fn fmt(&self, f: &mut Formatter) -> Result { f.debug_list().entries(self.iter()).finish() } }
    impl<T: Debug, const N: usize> Debug for [T; N] { fn fmt(&self, f: &mut Formatter) -> Result { f.debug_list().entries(self.iter()).finish() } }
}

pub mod error {
    use crate::fmt::{Debug, Display, Formatter};
    pub trait Error: Debug + Display {}
    struct Text(String);
    impl Debug for Text { fn fmt(&self, f: &mut Formatter) -> crate::fmt::Result { Debug::fmt(&self.0, f) } }
    impl Display for Text { fn fmt(&self, f: &mut Formatter) -> crate::fmt::Result { f.pad(&self.0) } }
    impl Error for Text {}
    impl Error for crate::fmt::Error {}
    impl<E: Error> From<E> for Box<dyn Error> { fn from(e: E) -> Box<dyn Error> { Box::new(e) } }
    impl From<&str> for Box<dyn Error> { fn from(s: &str) -> Box<dyn Error> { Box::new(Text(s.to_string())) } }
    impl From<String> for Box<dyn Error> { fn from(s: String) -> Box<dyn Error> { Box::new(Text(s)) } }
}

pub mod collections {
    pub use hash_map::HashMap;
    pub use hash_set::HashSet;
    pub use btree_map::BTreeMap;
    pub use btree_set::BTreeSet;
    pub use deque::VecDeque;
    pub use heap::BinaryHeap;

    pub mod hash_map {
        use crate::__rt::Table;
        use crate::fmt::{Debug, Formatter};
        use crate::hash::{__Key, Hash};
        use crate::iter::Iter;
        /// `v` holds the values. `k` holds the keys, if they aren't their own hash keys.
        pub struct HashMap<K, V> { n: usize, v: Table<V>, k: Option<Table<K>> }
        fn no_keys<K>() -> Option<Table<K>> { luau!("$simple(K, nil, {})") }
        fn iter_<K, V>(m: &HashMap<K, V>) -> Iter<(&K, &V)> { luau!("rt.map_iter($m, $nullable(V))") }
        fn drain_<K, V>(m: &HashMap<K, V>) -> Iter<(K, V)> { luau!("rt.map_iter($m, $nullable(V))") }
        fn keys_<K, V>(m: &HashMap<K, V>) -> Iter<&K> { luau!("rt.map_keys($m)") }
        fn values_<K, V>(m: &HashMap<K, V>) -> Iter<&V> { luau!("rt.map_values($m)") }
        fn hash_keys_<K, V>(m: &HashMap<K, V>) -> Vec<__Key> { luau!("rt.hash_keys($m)") }
        impl<K, V> HashMap<K, V> {
            pub fn new() -> HashMap<K, V> { HashMap { n: 0, v: Table::new(), k: no_keys() } }
            pub fn with_capacity(n: usize) -> HashMap<K, V> { HashMap::new() }
            pub fn len(&self) -> usize { self.n }
            pub fn is_empty(&self) -> bool { self.n == 0 }
            pub fn clear(&mut self) { *self = HashMap::new(); }
            pub fn iter(&self) -> Iter<(&K, &V)> { iter_(self) }
            pub fn keys(&self) -> Iter<&K> { keys_(self) }
            pub fn values(&self) -> Iter<&V> { values_(self) }
            pub fn into_keys(self) -> Iter<K> { drain_(&self).map(|(k, _)| k) }
            pub fn into_values(self) -> Iter<V> { drain_(&self).map(|(_, v)| v) }
            pub fn values_mut(&mut self) -> Iter<&mut V> { hash_keys_(self).into_iter().map(move |k| self.v.at(k)) }
            pub fn drain(&mut self) -> Iter<(K, V)> {
                let all: Vec<(K, V)> = drain_(self).collect();
                self.clear();
                all.into_iter()
            }
        }
        impl<K: Eq + Hash, V> HashMap<K, V> {
            pub fn insert(&mut self, k: K, v: V) -> Option<V> {
                let h = k.__key();
                let old = self.v.raw(&h);
                if old.is_none() {
                    self.n += 1;
                    if let Some(keys) = &self.k { keys.set(h, k); }
                }
                self.v.set(h, v);
                old
            }
            pub fn get<Q: Hash>(&self, k: &Q) -> Option<&V> where K: Borrow<Q> { self.v.get(&k.__key()) }
            pub fn contains_key<Q: Hash>(&self, k: &Q) -> bool where K: Borrow<Q> { self.v.get(&k.__key()).is_some() }
            pub fn get_mut<Q: Hash>(&mut self, k: &Q) -> Option<&mut V> where K: Borrow<Q> {
                let h = k.__key();
                if self.v.get(&h).is_some() { Some(self.v.at(h)) } else { None }
            }
            pub fn remove<Q: Hash>(&mut self, k: &Q) -> Option<V> where K: Borrow<Q> {
                let h = k.__key();
                let old = self.v.raw(&h);
                if old.is_some() {
                    self.n -= 1;
                    self.v.unset(&h);
                    if let Some(keys) = &self.k { keys.unset(&h); }
                }
                old
            }
            pub fn get_key_value<Q: Hash>(&self, k: &Q) -> Option<(&K, &V)> where K: Borrow<Q> {
                let h = k.__key();
                let v = self.v.get(&h)?;
                Some((self.__key_at(h), v))
            }
            pub fn remove_entry<Q: Hash>(&mut self, k: &Q) -> Option<(K, V)> where K: Borrow<Q> {
                let h = k.__key();
                if self.v.get(&h).is_none() { return None; }
                let key = self.__key_of(h);
                Some((key, self.remove(k)?))
            }
            fn __key_of(&self, h: __Key) -> K { luau!("if $self.k then $self.k[$h] else $h") }
            fn __key_at(&self, h: __Key) -> &K { luau!("if $self.k then $self.k[$h] else $h") }
            pub fn entry(&mut self, k: K) -> Entry<K, V> { Entry { h: k.__key(), map: self, key: k } }
            pub fn retain<F: FnMut(&K, &mut V) -> bool>(&mut self, f: F) {
                for h in hash_keys_(self) {
                    let key: K = match &self.k { Some(keys) => keys.raw(&h).unwrap(), None => as_key_(h) };
                    if !f(&key, self.v.at(h)) {
                        self.n -= 1;
                        self.v.unset(&h);
                        if let Some(keys) = &self.k { keys.unset(&h); }
                    }
                }
            }
            pub fn iter_mut(&mut self) -> Iter<(&K, &mut V)> {
                hash_keys_(self).into_iter().map(move |h| {
                    let key: &K = match &self.k { Some(keys) => keys.get(&h).unwrap(), None => as_key_ref_(h) };
                    (key, self.v.at(h))
                })
            }
        }
        fn as_key_<K>(h: __Key) -> K { luau!("$h") }
        fn as_key_ref_<K>(h: __Key) -> &K { luau!("$h") }
        /// Which types can look up a key.
        pub trait Borrow<Q> {}
        impl<T> Borrow<T> for T {}
        impl Borrow<str> for String {}
        impl<T> Borrow<T> for &T {}
        impl<T> Borrow<[T]> for Vec<T> {}

        pub struct Entry<K, V> { h: __Key, map: &mut HashMap<K, V>, key: K }
        impl<K: Eq + Hash, V> Entry<K, V> {
            pub fn or_insert(self, v: V) -> &mut V { self.or_insert_with(move || v) }
            pub fn or_insert_with<F: FnOnce() -> V>(self, f: F) -> &mut V {
                if self.map.v.get(&self.h).is_none() { let v = f(); self.map.insert(self.key, v); }
                self.map.v.at(self.h)
            }
            pub fn and_modify<F: FnOnce(&mut V)>(self, f: F) -> Entry<K, V> {
                if self.map.v.get(&self.h).is_some() { f(self.map.v.at(self.h)); }
                self
            }
            pub fn key(&self) -> &K { &self.key }
        }
        impl<K: Eq + Hash, V: Default> Entry<K, V> { pub fn or_default(self) -> &mut V { self.or_insert_with(|| V::default()) } }

        impl<K, V> HashMap<K, V> {
            pub fn reserve(&mut self, n: usize) {}
            pub fn shrink_to_fit(&mut self) {}
        }
        impl<K, V> Default for HashMap<K, V> { fn default() -> Self { HashMap::new() } }
        impl<K: Clone + Eq + Hash, V: Clone> Clone for HashMap<K, V> {
            fn clone(&self) -> Self {
                let mut out = HashMap::new();
                for (k, v) in iter_(self) { out.insert(k.clone(), v.clone()); }
                out
            }
        }
        impl<K: Eq + Hash, V: PartialEq> PartialEq for HashMap<K, V> {
            fn eq(&self, o: &Self) -> bool {
                if self.n != o.n { return false; }
                for (k, v) in iter_(self) {
                    match o.v.get(&k.__key()) { Some(w) => if *v != *w { return false; }, None => return false }
                }
                true
            }
        }
        impl<K: Eq + Hash, V: Eq> Eq for HashMap<K, V> {}
        impl<K: Debug, V: Debug> Debug for HashMap<K, V> {
            fn fmt(&self, f: &mut Formatter) -> crate::fmt::Result { f.debug_map().entries(iter_(self)).finish() }
        }
        impl<K: Eq + Hash + Borrow<Q>, Q: Hash, V> crate::ops::Index<&Q> for HashMap<K, V> {
            type Output = V;
            fn index(&self, k: &Q) -> &V { self.v.get(&k.__key()).expect("no entry found for key") }
        }
        impl<K, V> IntoIterator for HashMap<K, V> { type Item = (K, V); type IntoIter = Iter<(K, V)>; fn into_iter(self) -> Iter<(K, V)> { drain_(&self) } }
        impl<K, V> IntoIterator for &HashMap<K, V> { type Item = (&K, &V); type IntoIter = Iter<(&K, &V)>; fn into_iter(self) -> Iter<(&K, &V)> { iter_(self) } }
        impl<K: Eq + Hash, V> IntoIterator for &mut HashMap<K, V> { type Item = (&K, &mut V); type IntoIter = Iter<(&K, &mut V)>; fn into_iter(self) -> Iter<(&K, &mut V)> { self.iter_mut() } }
        impl<K: Eq + Hash, V> FromIterator<(K, V)> for HashMap<K, V> {
            fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> Self {
                let mut out = HashMap::new();
                for (k, v) in iter { out.insert(k, v); }
                out
            }
        }
        impl<K: Eq + Hash, V> Extend<(K, V)> for HashMap<K, V> {
            fn extend<I: IntoIterator<Item = (K, V)>>(&mut self, iter: I) { for (k, v) in iter { self.insert(k, v); } }
        }
        impl<K: Eq + Hash, V, const N: usize> From<[(K, V); N]> for HashMap<K, V> { fn from(all: [(K, V); N]) -> Self { HashMap::from_iter(all) } }
    }

    pub mod hash_set {
        use super::hash_map::{Borrow, HashMap};
        use crate::fmt::{Debug, Formatter};
        use crate::hash::Hash;
        use crate::iter::Iter;
        pub struct HashSet<T> { map: HashMap<T, bool> }
        impl<T> HashSet<T> {
            pub fn new() -> HashSet<T> { HashSet { map: HashMap::new() } }
            pub fn with_capacity(n: usize) -> HashSet<T> { HashSet::new() }
            pub fn len(&self) -> usize { self.map.len() }
            pub fn is_empty(&self) -> bool { self.map.is_empty() }
            pub fn clear(&mut self) { self.map.clear(); }
            pub fn iter(&self) -> Iter<&T> { self.map.keys() }
            pub fn drain(&mut self) -> Iter<T> { self.map.drain().map(|(k, _)| k) }
        }
        impl<T: Eq + Hash> HashSet<T> {
            pub fn insert(&mut self, x: T) -> bool { if self.map.contains_key(&x) { false } else { self.map.insert(x, true); true } }
            pub fn contains<Q: Hash>(&self, x: &Q) -> bool where T: Borrow<Q> { self.map.contains_key(x) }
            pub fn remove<Q: Hash>(&mut self, x: &Q) -> bool where T: Borrow<Q> { self.map.remove(x).is_some() }
            pub fn retain<F: FnMut(&T) -> bool>(&mut self, f: F) { self.map.retain(|k, _| f(k)); }
            pub fn union(&self, o: &HashSet<T>) -> Iter<&T> { self.iter().chain(o.iter().filter(move |x| !self.contains(*x))) }
            pub fn intersection(&self, o: &HashSet<T>) -> Iter<&T> { self.iter().filter(move |x| o.contains(*x)) }
            pub fn difference(&self, o: &HashSet<T>) -> Iter<&T> { self.iter().filter(move |x| !o.contains(*x)) }
            pub fn symmetric_difference(&self, o: &HashSet<T>) -> Iter<&T> { self.difference(o).chain(o.difference(self)) }
            pub fn get<Q: Hash>(&self, x: &Q) -> Option<&T> where T: Borrow<Q> { self.map.get_key_value(x).map(|(k, _)| k) }
            pub fn take<Q: Hash>(&mut self, x: &Q) -> Option<T> where T: Borrow<Q> { self.map.remove_entry(x).map(|(k, _)| k) }
            pub fn is_subset(&self, o: &HashSet<T>) -> bool { self.iter().all(|x| o.contains(x)) }
            pub fn is_superset(&self, o: &HashSet<T>) -> bool { o.is_subset(self) }
            pub fn is_disjoint(&self, o: &HashSet<T>) -> bool { !self.iter().any(|x| o.contains(x)) }
        }
        impl<T: Eq + Hash + Clone> crate::ops::BitOr<&HashSet<T>> for &HashSet<T> { type Output = HashSet<T>; fn bitor(self, o: &HashSet<T>) -> HashSet<T> { self.union(o).cloned().collect() } }
        impl<T: Eq + Hash + Clone> crate::ops::BitAnd<&HashSet<T>> for &HashSet<T> { type Output = HashSet<T>; fn bitand(self, o: &HashSet<T>) -> HashSet<T> { self.intersection(o).cloned().collect() } }
        impl<T: Eq + Hash + Clone> crate::ops::Sub<&HashSet<T>> for &HashSet<T> { type Output = HashSet<T>; fn sub(self, o: &HashSet<T>) -> HashSet<T> { self.difference(o).cloned().collect() } }
        impl<T: Eq + Hash + Clone> crate::ops::BitXor<&HashSet<T>> for &HashSet<T> { type Output = HashSet<T>; fn bitxor(self, o: &HashSet<T>) -> HashSet<T> { self.symmetric_difference(o).cloned().collect() } }
        impl<T> Default for HashSet<T> { fn default() -> Self { HashSet::new() } }
        impl<T: Clone + Eq + Hash> Clone for HashSet<T> { fn clone(&self) -> Self { HashSet { map: self.map.clone() } } }
        impl<T: Eq + Hash> PartialEq for HashSet<T> { fn eq(&self, o: &Self) -> bool { self.len() == o.len() && self.is_subset(o) } }
        impl<T: Eq + Hash> Eq for HashSet<T> {}
        impl<T: Debug> Debug for HashSet<T> { fn fmt(&self, f: &mut Formatter) -> crate::fmt::Result { f.debug_set().entries(self.iter()).finish() } }
        impl<T> IntoIterator for HashSet<T> { type Item = T; type IntoIter = Iter<T>; fn into_iter(self) -> Iter<T> { self.map.into_keys() } }
        impl<T> IntoIterator for &HashSet<T> { type Item = &T; type IntoIter = Iter<&T>; fn into_iter(self) -> Iter<&T> { self.iter() } }
        impl<T: Eq + Hash> FromIterator<T> for HashSet<T> {
            fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self { let mut out = HashSet::new(); for x in iter { out.insert(x); } out }
        }
        impl<T: Eq + Hash> Extend<T> for HashSet<T> { fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) { for x in iter { self.insert(x); } } }
        impl<T: Eq + Hash, const N: usize> From<[T; N]> for HashSet<T> { fn from(all: [T; N]) -> Self { HashSet::from_iter(all) } }
    }

    pub mod btree_map {
        use super::hash_map::Borrow;
        use crate::cmp::Ordering;
        use crate::fmt::{Debug, Formatter};
        use crate::iter::Iter;
        use crate::ops::{Range, RangeFrom, RangeFull, RangeInclusive, RangeTo, RangeToInclusive};
        /// Two lists in the keys' order.
        #[derive(Clone, PartialEq, Eq)]
        pub struct BTreeMap<K, V> { keys: Vec<K>, vals: Vec<V> }
        fn find_<K: Ord, Q: Ord>(keys: &[K], k: &Q) -> Result<usize, usize> { keys.binary_search_by(|x| as_::<K, Q>(x).cmp(k)) }
        fn as_<K, Q>(k: &K) -> &Q { luau!("$k") }
        impl<K: PartialOrd, V: PartialOrd> PartialOrd for BTreeMap<K, V> {
            fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
                let mut b = o.iter();
                for x in self.iter() {
                    let Some(y) = b.next() else { return Some(Ordering::Greater) };
                    let c = x.partial_cmp(&y);
                    if c != Some(Ordering::Equal) { return c; }
                }
                Some(if b.next().is_some() { Ordering::Less } else { Ordering::Equal })
            }
        }
        impl<K: Ord, V: Ord> Ord for BTreeMap<K, V> { fn cmp(&self, o: &Self) -> Ordering { self.partial_cmp(o).unwrap() } }
        /// The places in a sorted list where a range starts and ends.
        pub trait __KeyRange<K> { fn __span(&self, keys: &[K]) -> (usize, usize); }
        fn from_<K: Ord>(keys: &[K], k: &K) -> usize { keys.partition_point(|x| *x < *k) }
        fn past_<K: Ord>(keys: &[K], k: &K) -> usize { keys.partition_point(|x| *x <= *k) }
        fn both_<K: Ord>(lo: &K, hi: &K, span: (usize, usize)) -> (usize, usize) {
            if *lo > *hi { panic!("range start is greater than range end in BTreeMap") }
            span
        }
        impl<K: Ord> __KeyRange<K> for Range<K> { fn __span(&self, keys: &[K]) -> (usize, usize) { both_(&self.start, &self.end, (from_(keys, &self.start), from_(keys, &self.end))) } }
        impl<K: Ord> __KeyRange<K> for RangeInclusive<K> { fn __span(&self, keys: &[K]) -> (usize, usize) { both_(self.start(), self.end(), (from_(keys, self.start()), past_(keys, self.end()))) } }
        impl<K: Ord> __KeyRange<K> for RangeFrom<K> { fn __span(&self, keys: &[K]) -> (usize, usize) { (from_(keys, &self.start), keys.len()) } }
        impl<K: Ord> __KeyRange<K> for RangeTo<K> { fn __span(&self, keys: &[K]) -> (usize, usize) { (0, from_(keys, &self.end)) } }
        impl<K: Ord> __KeyRange<K> for RangeToInclusive<K> { fn __span(&self, keys: &[K]) -> (usize, usize) { (0, past_(keys, &self.end)) } }
        impl<K> __KeyRange<K> for RangeFull { fn __span(&self, keys: &[K]) -> (usize, usize) { (0, keys.len()) } }
        impl<K, V> BTreeMap<K, V> {
            pub fn new() -> BTreeMap<K, V> { BTreeMap { keys: Vec::new(), vals: Vec::new() } }
            pub fn len(&self) -> usize { self.keys.len() }
            pub fn is_empty(&self) -> bool { self.keys.is_empty() }
            pub fn clear(&mut self) { self.keys.clear(); self.vals.clear(); }
            pub fn iter(&self) -> Iter<(&K, &V)> { self.keys.iter().zip(self.vals.iter()) }
            pub fn iter_mut(&mut self) -> Iter<(&K, &mut V)> { self.keys.iter().zip(self.vals.iter_mut()) }
            pub fn keys(&self) -> Iter<&K> { self.keys.iter() }
            pub fn values(&self) -> Iter<&V> { self.vals.iter() }
            pub fn values_mut(&mut self) -> Iter<&mut V> { self.vals.iter_mut() }
            pub fn into_keys(self) -> Iter<K> { self.keys.into_iter() }
            pub fn into_values(self) -> Iter<V> { self.vals.into_iter() }
            pub fn first_key_value(&self) -> Option<(&K, &V)> { self.iter().next() }
            pub fn last_key_value(&self) -> Option<(&K, &V)> { self.iter().next_back() }
            pub fn pop_first(&mut self) -> Option<(K, V)> { if self.is_empty() { None } else { Some((self.keys.remove(0), self.vals.remove(0))) } }
            pub fn pop_last(&mut self) -> Option<(K, V)> { let k = self.keys.pop()?; Some((k, self.vals.pop()?)) }
        }
        impl<K: Ord, V> BTreeMap<K, V> {
            pub fn insert(&mut self, k: K, v: V) -> Option<V> {
                match find_(&self.keys, &k) {
                    Ok(i) => Some(crate::mem::replace(&mut self.vals[i], v)),
                    Err(i) => { self.keys.insert(i, k); self.vals.insert(i, v); None }
                }
            }
            pub fn get<Q: Ord>(&self, k: &Q) -> Option<&V> where K: Borrow<Q> { match find_(&self.keys, k) { Ok(i) => Some(&self.vals[i]), Err(_) => None } }
            pub fn get_mut<Q: Ord>(&mut self, k: &Q) -> Option<&mut V> where K: Borrow<Q> { match find_(&self.keys, k) { Ok(i) => Some(&mut self.vals[i]), Err(_) => None } }
            pub fn contains_key<Q: Ord>(&self, k: &Q) -> bool where K: Borrow<Q> { find_(&self.keys, k).is_ok() }
            pub fn remove<Q: Ord>(&mut self, k: &Q) -> Option<V> where K: Borrow<Q> {
                match find_(&self.keys, k) { Ok(i) => { self.keys.remove(i); Some(self.vals.remove(i)) } Err(_) => None }
            }
            pub fn range<R: __KeyRange<K>>(&self, r: R) -> Iter<(&K, &V)> {
                let (lo, hi) = r.__span(&self.keys);
                self.keys[lo..hi].iter().zip(self.vals[lo..hi].iter())
            }
            pub fn entry(&mut self, k: K) -> Entry<K, V> { Entry { map: self, key: k } }
            pub fn retain<F: FnMut(&K, &mut V) -> bool>(&mut self, f: F) {
                let mut i = 0;
                while i < self.keys.len() {
                    if f(&self.keys[i], &mut self.vals[i]) { i += 1; } else { self.keys.remove(i); self.vals.remove(i); }
                }
            }
        }
        pub struct Entry<K, V> { map: &mut BTreeMap<K, V>, key: K }
        impl<K: Ord, V> Entry<K, V> {
            pub fn or_insert(self, v: V) -> &mut V { self.or_insert_with(move || v) }
            pub fn or_insert_with<F: FnOnce() -> V>(self, f: F) -> &mut V {
                match find_(&self.map.keys, &self.key) {
                    Ok(i) => &mut self.map.vals[i],
                    Err(i) => { let v = f(); self.map.keys.insert(i, self.key); self.map.vals.insert(i, v); &mut self.map.vals[i] }
                }
            }
            pub fn and_modify<F: FnOnce(&mut V)>(self, f: F) -> Entry<K, V> {
                if let Ok(i) = find_(&self.map.keys, &self.key) { f(&mut self.map.vals[i]); }
                self
            }
        }
        impl<K: Ord, V: Default> Entry<K, V> { pub fn or_default(self) -> &mut V { self.or_insert_with(|| V::default()) } }
        impl<K: Ord, V> BTreeMap<K, V> {
            pub fn range_mut<R: __KeyRange<K>>(&mut self, r: R) -> Iter<(&K, &mut V)> {
                let (lo, hi) = r.__span(&self.keys);
                self.iter_mut().skip(lo).take(hi - lo)
            }
            pub fn append(&mut self, o: &mut BTreeMap<K, V>) { for (k, v) in crate::mem::take(o) { self.insert(k, v); } }
            pub fn split_off<Q: Ord>(&mut self, k: &Q) -> BTreeMap<K, V> where K: Borrow<Q> {
                let i = match find_(&self.keys, k) { Ok(i) => i, Err(i) => i };
                BTreeMap { keys: self.keys.split_off(i), vals: self.vals.split_off(i) }
            }
            pub fn get_key_value<Q: Ord>(&self, k: &Q) -> Option<(&K, &V)> where K: Borrow<Q> { match find_(&self.keys, k) { Ok(i) => Some((&self.keys[i], &self.vals[i])), Err(_) => None } }
            pub fn remove_entry<Q: Ord>(&mut self, k: &Q) -> Option<(K, V)> where K: Borrow<Q> {
                match find_(&self.keys, k) { Ok(i) => Some((self.keys.remove(i), self.vals.remove(i))), Err(_) => None }
            }
        }
        impl<K, V> Default for BTreeMap<K, V> { fn default() -> Self { BTreeMap::new() } }
        impl<K: Debug, V: Debug> Debug for BTreeMap<K, V> { fn fmt(&self, f: &mut Formatter) -> crate::fmt::Result { f.debug_map().entries(self.iter()).finish() } }
        impl<K: Ord + Borrow<Q>, Q: Ord, V> crate::ops::Index<&Q> for BTreeMap<K, V> { type Output = V; fn index(&self, k: &Q) -> &V { self.get(k).expect("no entry found for key") } }
        impl<K, V> IntoIterator for BTreeMap<K, V> { type Item = (K, V); type IntoIter = Iter<(K, V)>; fn into_iter(self) -> Iter<(K, V)> { self.keys.into_iter().zip(self.vals.into_iter()) } }
        impl<K, V> IntoIterator for &BTreeMap<K, V> { type Item = (&K, &V); type IntoIter = Iter<(&K, &V)>; fn into_iter(self) -> Iter<(&K, &V)> { self.iter() } }
        impl<K, V> IntoIterator for &mut BTreeMap<K, V> { type Item = (&K, &mut V); type IntoIter = Iter<(&K, &mut V)>; fn into_iter(self) -> Iter<(&K, &mut V)> { self.iter_mut() } }
        impl<K: Ord, V> FromIterator<(K, V)> for BTreeMap<K, V> {
            fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> Self { let mut out = BTreeMap::new(); for (k, v) in iter { out.insert(k, v); } out }
        }
        impl<K: Ord, V> Extend<(K, V)> for BTreeMap<K, V> { fn extend<I: IntoIterator<Item = (K, V)>>(&mut self, iter: I) { for (k, v) in iter { self.insert(k, v); } } }
        impl<K: Ord, V, const N: usize> From<[(K, V); N]> for BTreeMap<K, V> { fn from(all: [(K, V); N]) -> Self { BTreeMap::from_iter(all) } }
    }

    pub mod btree_set {
        use super::hash_map::Borrow;
        use crate::fmt::{Debug, Formatter};
        use crate::iter::Iter;
        #[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
        pub struct BTreeSet<T> { keys: Vec<T> }
        fn find_<K: Ord, Q: Ord>(keys: &[K], k: &Q) -> Result<usize, usize> { keys.binary_search_by(|x| as_::<K, Q>(x).cmp(k)) }
        fn as_<K, Q>(k: &K) -> &Q { luau!("$k") }
        fn __sorted<T: Ord>(all: Vec<&T>) -> Iter<&T> { let mut all = all; all.sort(); all.into_iter() }
        impl<T> BTreeSet<T> {
            pub fn new() -> BTreeSet<T> { BTreeSet { keys: Vec::new() } }
            pub fn len(&self) -> usize { self.keys.len() }
            pub fn is_empty(&self) -> bool { self.keys.is_empty() }
            pub fn clear(&mut self) { self.keys.clear(); }
            pub fn iter(&self) -> Iter<&T> { self.keys.iter() }
            pub fn first(&self) -> Option<&T> { self.keys.first() }
            pub fn last(&self) -> Option<&T> { self.keys.last() }
            pub fn pop_first(&mut self) -> Option<T> { if self.is_empty() { None } else { Some(self.keys.remove(0)) } }
            pub fn pop_last(&mut self) -> Option<T> { self.keys.pop() }
        }
        impl<T: Ord> BTreeSet<T> {
            pub fn range<R: super::btree_map::__KeyRange<T>>(&self, r: R) -> Iter<&T> { let (lo, hi) = r.__span(&self.keys); self.keys[lo..hi].iter() }
            pub fn insert(&mut self, x: T) -> bool { match find_(&self.keys, &x) { Ok(_) => false, Err(i) => { self.keys.insert(i, x); true } } }
            pub fn contains<Q: Ord>(&self, x: &Q) -> bool where T: Borrow<Q> { find_(&self.keys, x).is_ok() }
            pub fn remove<Q: Ord>(&mut self, x: &Q) -> bool where T: Borrow<Q> { match find_(&self.keys, x) { Ok(i) => { self.keys.remove(i); true } Err(_) => false } }
            pub fn retain<F: FnMut(&T) -> bool>(&mut self, f: F) { self.keys.retain(f); }
            pub fn difference(&self, o: &BTreeSet<T>) -> Iter<&T> { self.iter().filter(move |x| !o.contains(*x)) }
            pub fn intersection(&self, o: &BTreeSet<T>) -> Iter<&T> { self.iter().filter(move |x| o.contains(*x)) }
            pub fn union(&self, o: &BTreeSet<T>) -> Iter<&T> { __sorted(self.iter().chain(o.difference(self)).collect()) }
            pub fn symmetric_difference(&self, o: &BTreeSet<T>) -> Iter<&T> { __sorted(self.difference(o).chain(o.difference(self)).collect()) }
            pub fn is_superset(&self, o: &BTreeSet<T>) -> bool { o.is_subset(self) }
            pub fn is_disjoint(&self, o: &BTreeSet<T>) -> bool { !self.iter().any(|x| o.contains(x)) }
            pub fn get<Q: Ord>(&self, x: &Q) -> Option<&T> where T: Borrow<Q> { let i = find_(&self.keys, x).ok()?; Some(&self.keys[i]) }
            pub fn take<Q: Ord>(&mut self, x: &Q) -> Option<T> where T: Borrow<Q> { let i = find_(&self.keys, x).ok()?; Some(self.keys.remove(i)) }
            pub fn is_subset(&self, o: &BTreeSet<T>) -> bool { self.iter().all(|x| o.contains(x)) }
        }
        impl<T: Ord + Clone> crate::ops::BitOr<&BTreeSet<T>> for &BTreeSet<T> { type Output = BTreeSet<T>; fn bitor(self, o: &BTreeSet<T>) -> BTreeSet<T> { self.union(o).cloned().collect() } }
        impl<T: Ord + Clone> crate::ops::BitAnd<&BTreeSet<T>> for &BTreeSet<T> { type Output = BTreeSet<T>; fn bitand(self, o: &BTreeSet<T>) -> BTreeSet<T> { self.intersection(o).cloned().collect() } }
        impl<T: Ord + Clone> crate::ops::Sub<&BTreeSet<T>> for &BTreeSet<T> { type Output = BTreeSet<T>; fn sub(self, o: &BTreeSet<T>) -> BTreeSet<T> { self.difference(o).cloned().collect() } }
        impl<T: Ord + Clone> crate::ops::BitXor<&BTreeSet<T>> for &BTreeSet<T> { type Output = BTreeSet<T>; fn bitxor(self, o: &BTreeSet<T>) -> BTreeSet<T> { self.symmetric_difference(o).cloned().collect() } }
        impl<T: Ord> BTreeSet<T> {
            pub fn append(&mut self, o: &mut BTreeSet<T>) { for x in crate::mem::take(o) { self.insert(x); } }
            pub fn split_off<Q: Ord>(&mut self, x: &Q) -> BTreeSet<T> where T: Borrow<Q> {
                let i = match find_(&self.keys, x) { Ok(i) => i, Err(i) => i };
                BTreeSet { keys: self.keys.split_off(i) }
            }
        }
        impl<T> Default for BTreeSet<T> { fn default() -> Self { BTreeSet::new() } }
        impl<T: Debug> Debug for BTreeSet<T> { fn fmt(&self, f: &mut Formatter) -> crate::fmt::Result { f.debug_set().entries(self.iter()).finish() } }
        impl<T> IntoIterator for BTreeSet<T> { type Item = T; type IntoIter = Iter<T>; fn into_iter(self) -> Iter<T> { self.keys.into_iter() } }
        impl<T> IntoIterator for &BTreeSet<T> { type Item = &T; type IntoIter = Iter<&T>; fn into_iter(self) -> Iter<&T> { self.iter() } }
        impl<T: Ord> FromIterator<T> for BTreeSet<T> { fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self { let mut out = BTreeSet::new(); for x in iter { out.insert(x); } out } }
        impl<T: Ord> Extend<T> for BTreeSet<T> { fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) { for x in iter { self.insert(x); } } }
        impl<T: Ord, const N: usize> From<[T; N]> for BTreeSet<T> { fn from(all: [T; N]) -> Self { BTreeSet::from_iter(all) } }
    }

    /// Rust's own steps, so that equal items come out in the same order.
    pub mod heap {
        use crate::fmt::{Debug, Formatter};
        use crate::iter::Iter;
        #[derive(Clone)]
        pub struct BinaryHeap<T> { data: Vec<T> }
        impl<T> BinaryHeap<T> {
            pub fn len(&self) -> usize { self.data.len() }
            pub fn is_empty(&self) -> bool { self.data.is_empty() }
            pub fn clear(&mut self) { self.data.clear(); }
            pub fn iter(&self) -> Iter<&T> { self.data.iter() }
            pub fn peek(&self) -> Option<&T> { self.data.first() }
            pub fn into_vec(self) -> Vec<T> { self.data }
            pub fn drain(&mut self) -> Iter<T> { self.data.drain(..) }
        }
        impl<T: Ord> BinaryHeap<T> {
            pub fn new() -> BinaryHeap<T> { BinaryHeap { data: Vec::new() } }
            pub fn with_capacity(n: usize) -> BinaryHeap<T> { BinaryHeap::new() }
            pub fn push(&mut self, x: T) { self.data.push(x); let last = self.data.len() - 1; self.__up(0, last); }
            pub fn pop(&mut self) -> Option<T> {
                let last = self.data.len();
                if last == 0 { return None; }
                self.data.swap(0, last - 1);
                let top = self.data.pop();
                if last > 1 { self.__to_bottom(); }
                top
            }
            pub fn into_sorted_vec(self) -> Vec<T> {
                let mut all = self;
                let mut end = all.data.len();
                while end > 1 { end -= 1; all.data.swap(0, end); all.__down(0, end); }
                all.data
            }
            pub fn append(&mut self, o: &mut BinaryHeap<T>) {
                if self.len() < o.len() { crate::mem::swap(self, o); }
                let start = self.len();
                self.data.append(&mut o.data);
                self.__tail(start);
            }
            pub fn retain<F: FnMut(&T) -> bool>(&mut self, f: F) {
                let mut first = self.len();
                let mut i = 0;
                self.data.retain(|x| {
                    let keep = f(x);
                    if !keep && i < first { first = i; }
                    i += 1;
                    keep
                });
                self.__tail(first);
            }
            fn __up(&mut self, start: usize, from: usize) {
                let mut at = from;
                while at > start {
                    let parent = (at - 1) / 2;
                    if self.data[at] <= self.data[parent] { break; }
                    self.data.swap(at, parent);
                    at = parent;
                }
            }
            fn __down(&mut self, from: usize, end: usize) {
                let mut at = from;
                let mut child = 2 * at + 1;
                while child + 2 <= end {
                    if self.data[child] <= self.data[child + 1] { child += 1; }
                    if self.data[at] >= self.data[child] { return; }
                    self.data.swap(at, child);
                    at = child;
                    child = 2 * at + 1;
                }
                if child + 1 == end && self.data[at] < self.data[child] { self.data.swap(at, child); }
            }
            fn __to_bottom(&mut self) {
                let end = self.data.len();
                let mut at = 0;
                let mut child = 1;
                while child + 2 <= end {
                    if self.data[child] <= self.data[child + 1] { child += 1; }
                    self.data.swap(at, child);
                    at = child;
                    child = 2 * at + 1;
                }
                if child + 1 == end { self.data.swap(at, child); at = child; }
                self.__up(0, at);
            }
            fn __rebuild(&mut self) { let end = self.data.len(); let mut n = end / 2; while n > 0 { n -= 1; self.__down(n, end); } }
            fn __tail(&mut self, start: usize) {
                let len = self.data.len();
                if start >= len { return; }
                let tail = len - start;
                let rebuild = if start < tail { true }
                    else if len <= 2048 { 2 * len < tail * (start as u32).ilog2() as usize }
                    else { 2 * len < tail * 11 };
                if rebuild { self.__rebuild(); } else { for i in start..len { self.__up(0, i); } }
            }
        }
        impl<T: Ord> Default for BinaryHeap<T> { fn default() -> Self { BinaryHeap::new() } }
        impl<T: Debug> Debug for BinaryHeap<T> { fn fmt(&self, f: &mut Formatter) -> crate::fmt::Result { self.data.fmt(f) } }
        impl<T> IntoIterator for BinaryHeap<T> { type Item = T; type IntoIter = Iter<T>; fn into_iter(self) -> Iter<T> { self.data.into_iter() } }
        impl<T> IntoIterator for &BinaryHeap<T> { type Item = &T; type IntoIter = Iter<&T>; fn into_iter(self) -> Iter<&T> { self.data.iter() } }
        impl<T: Ord> From<Vec<T>> for BinaryHeap<T> { fn from(data: Vec<T>) -> Self { let mut out = BinaryHeap { data }; out.__rebuild(); out } }
        impl<T: Ord, const N: usize> From<[T; N]> for BinaryHeap<T> { fn from(all: [T; N]) -> Self { BinaryHeap::from(Vec::from(all)) } }
        impl<T> From<BinaryHeap<T>> for Vec<T> { fn from(heap: BinaryHeap<T>) -> Vec<T> { heap.data } }
        impl<T: Ord> FromIterator<T> for BinaryHeap<T> { fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self { BinaryHeap::from(Vec::from_iter(iter)) } }
        impl<T: Ord> Extend<T> for BinaryHeap<T> {
            fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) { let start = self.data.len(); self.data.extend(iter); self.__tail(start); }
        }
    }

    pub mod deque {
        use crate::fmt::{Debug, Formatter};
        use crate::iter::Iter;
        #[derive(Clone, PartialEq, Eq)]
        pub struct VecDeque<T> { list: Vec<T> }
        impl<T> VecDeque<T> {
            pub fn new() -> VecDeque<T> { VecDeque { list: Vec::new() } }
            pub fn with_capacity(n: usize) -> VecDeque<T> { VecDeque::new() }
            pub fn len(&self) -> usize { self.list.len() }
            pub fn is_empty(&self) -> bool { self.list.is_empty() }
            pub fn clear(&mut self) { self.list.clear(); }
            pub fn push_back(&mut self, x: T) { self.list.push(x); }
            pub fn push_front(&mut self, x: T) { self.list.insert(0, x); }
            pub fn pop_back(&mut self) -> Option<T> { self.list.pop() }
            pub fn pop_front(&mut self) -> Option<T> { if self.is_empty() { None } else { Some(self.list.remove(0)) } }
            pub fn front(&self) -> Option<&T> { self.list.first() }
            pub fn back(&self) -> Option<&T> { self.list.last() }
            pub fn front_mut(&mut self) -> Option<&mut T> { self.list.first_mut() }
            pub fn back_mut(&mut self) -> Option<&mut T> { self.list.last_mut() }
            pub fn get(&self, i: usize) -> Option<&T> { self.list.get(i) }
            pub fn get_mut(&mut self, i: usize) -> Option<&mut T> { self.list.get_mut(i) }
            pub fn iter(&self) -> Iter<&T> { self.list.iter() }
            pub fn iter_mut(&mut self) -> Iter<&mut T> { self.list.iter_mut() }
            pub fn retain<F: FnMut(&T) -> bool>(&mut self, f: F) { self.list.retain(f); }
            pub fn rotate_left(&mut self, n: usize) { assert!(n <= self.len(), "assertion failed: n <= self.len()"); self.list.rotate_left(n); }
            pub fn rotate_right(&mut self, n: usize) { assert!(n <= self.len(), "assertion failed: n <= self.len()"); self.list.rotate_right(n); }
            pub fn remove(&mut self, i: usize) -> Option<T> { if i < self.len() { Some(self.list.remove(i)) } else { None } }
            pub fn insert(&mut self, i: usize, x: T) { assert!(i <= self.len(), "index out of bounds"); self.list.insert(i, x); }
            pub fn truncate(&mut self, n: usize) { self.list.truncate(n); }
            pub fn swap(&mut self, a: usize, b: usize) { assert!(a < self.len(), "assertion failed: i < self.len()"); assert!(b < self.len(), "assertion failed: j < self.len()"); self.list.swap(a, b); }
            pub fn drain<R: crate::ops::__Bounds>(&mut self, r: R) -> Iter<T> { self.list.drain(r) }
            pub fn append(&mut self, o: &mut VecDeque<T>) { self.list.append(&mut o.list); }
            pub fn make_contiguous(&mut self) -> &mut [T] { &mut self.list }
        }
        impl<T> From<VecDeque<T>> for Vec<T> { fn from(q: VecDeque<T>) -> Vec<T> { q.list } }
        impl<T: PartialEq> VecDeque<T> { pub fn contains(&self, x: &T) -> bool { self.list.contains(x) } }
        impl<T> VecDeque<T> {
            pub fn split_off(&mut self, i: usize) -> VecDeque<T> { VecDeque { list: self.list.split_off(i) } }
            pub fn range<R: crate::ops::__Bounds>(&self, r: R) -> Iter<&T> { self.list[r.__lo()..r.__hi(self.len())].iter() }
            pub fn swap_remove_back(&mut self, i: usize) -> Option<T> { if i < self.len() { Some(self.list.swap_remove(i)) } else { None } }
            pub fn swap_remove_front(&mut self, i: usize) -> Option<T> { if i < self.len() { self.list.swap(0, i); self.pop_front() } else { None } }
            pub fn partition_point<F: FnMut(&T) -> bool>(&self, f: F) -> usize { self.list.partition_point(f) }
            pub fn retain_mut<F: FnMut(&mut T) -> bool>(&mut self, f: F) { self.list.retain_mut(f); }
            pub fn resize_with<F: FnMut() -> T>(&mut self, n: usize, f: F) { self.list.resize_with(n, f); }
        }
        impl<T: Clone> VecDeque<T> { pub fn resize(&mut self, n: usize, x: T) { self.list.resize(n, x); } }
        impl<T: Ord> VecDeque<T> { pub fn binary_search(&self, x: &T) -> Result<usize, usize> { self.list.binary_search(x) } }
        impl<T> Default for VecDeque<T> { fn default() -> Self { VecDeque::new() } }
        impl<T: Debug> Debug for VecDeque<T> { fn fmt(&self, f: &mut Formatter) -> crate::fmt::Result { self.list.fmt(f) } }
        impl<T> crate::ops::Index<usize> for VecDeque<T> { type Output = T; fn index(&self, i: usize) -> &T { self.list.get(i).expect("Out of bounds access") } }
        impl<T> crate::ops::IndexMut<usize> for VecDeque<T> { fn index_mut(&mut self, i: usize) -> &mut T { self.list.get_mut(i).expect("Out of bounds access") } }
        impl<T> IntoIterator for VecDeque<T> { type Item = T; type IntoIter = Iter<T>; fn into_iter(self) -> Iter<T> { self.list.into_iter() } }
        impl<T> IntoIterator for &VecDeque<T> { type Item = &T; type IntoIter = Iter<&T>; fn into_iter(self) -> Iter<&T> { self.list.iter() } }
        impl<T> FromIterator<T> for VecDeque<T> { fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self { VecDeque { list: Vec::from_iter(iter) } } }
        impl<T> Extend<T> for VecDeque<T> { fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) { self.list.extend(iter); } }
        impl<T> From<Vec<T>> for VecDeque<T> { fn from(list: Vec<T>) -> Self { VecDeque { list } } }
        impl<T, const N: usize> From<[T; N]> for VecDeque<T> { fn from(all: [T; N]) -> Self { VecDeque { list: Vec::from(all) } } }
    }
}
