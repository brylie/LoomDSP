//! The desktop portal's reduced-motion setting, on Linux (ui-layer.md,
//! section 2, rule 12).

use crate::Motion;
use zbus::blocking::Connection;
use zbus::zvariant::OwnedValue;

/// `org.freedesktop.portal.Settings.ReadOne("org.freedesktop.appearance",
/// "reduced-motion")` on the session bus: `1` is `Reduce`, `0` ("no
/// preference") is `Allow`. A missing bus or portal, an unknown key, or a
/// value of another type is `None`, an ordinary answer on a desktop with no
/// portal, so nothing is logged. It can wait, so it runs on a thread of its
/// own.
pub(super) fn read() -> Option<Motion> {
    let connection = Connection::session().ok()?;
    let reply = connection
        .call_method(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.portal.Settings"),
            "ReadOne",
            &("org.freedesktop.appearance", "reduced-motion"),
        )
        .ok()?;
    let value: OwnedValue = reply.body().deserialize().ok()?;
    match u32::try_from(value).ok()? {
        0 => Some(Motion::Allow),
        1 => Some(Motion::Reduce),
        _ => None,
    }
}
