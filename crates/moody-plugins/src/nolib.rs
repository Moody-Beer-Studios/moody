//! On a page on the web there are no libraries to load: what `libloading` offers elsewhere, with
//! nothing ever to be found.

pub enum Library {}

pub struct Symbol<'a, T>(std::marker::PhantomData<&'a T>);

impl<T> std::ops::Deref for Symbol<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        unreachable!("no library was opened")
    }
}

impl Library {
    /// # Safety
    /// None is asked: it always fails. As `libloading`'s, so that its callers are the same.
    pub unsafe fn new(_: impl AsRef<std::ffi::OsStr>) -> Result<Self, String> {
        Err("a page on the web cannot load plug-ins".into())
    }

    /// # Safety
    /// As `new`.
    pub unsafe fn get<T>(&self, _: &[u8]) -> Result<Symbol<'_, T>, String> {
        match *self {}
    }
}
