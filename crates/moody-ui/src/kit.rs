//! The kit of components lives in moody-draw (`moody_draw::kit` says what is in it), so that a
//! page on the web draws them too. The tooltip is the app's: it reads the zone's pointer.

pub(crate) use moody_draw::kit::*;

pub(crate) mod tooltip;

pub(crate) use tooltip::tooltip;
