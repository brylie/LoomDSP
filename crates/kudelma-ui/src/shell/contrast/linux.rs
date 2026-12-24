//! The desktop portal's contrast setting, on Linux (ui-layer.md, section 2,
//! rule 12).

use crate::Contrast;
use zbus::blocking::Connection;
use zbus::zvariant::{OwnedValue, Value};

/// `org.freedesktop.portal.Settings.ReadOne("org.freedesktop.appearance",
/// "contrast")` on the session bus: `1` ("higher") is `More`, `0` ("no
/// preference") is `Standard`. An older portal has no `ReadOne`, only `Read`,
/// whose answer is the value wrapped in one more variant, so a failed
/// `ReadOne` asks `Read`. A missing bus or portal, an unknown key, or a
/// value of another type is `None`, an ordinary answer on a desktop with no
/// portal, so nothing is logged. It can wait, so it runs on a thread of its
/// own.
pub(super) fn read() -> Option<Contrast> {
    let connection = Connection::session().ok()?;
    let call = |method: &str| {
        connection
            .call_method(
                Some("org.freedesktop.portal.Desktop"),
                "/org/freedesktop/portal/desktop",
                Some("org.freedesktop.portal.Settings"),
                method,
                &("org.freedesktop.appearance", "contrast"),
            )
            .ok()
    };
    let number = match call("ReadOne") {
        Some(reply) => u32::try_from(reply.body().deserialize::<OwnedValue>().ok()?).ok()?,
        None => {
            let reply = call("Read")?;
            let body = reply.body();
            let outer: Value<'_> = body.deserialize().ok()?;
            let inner = match outer {
                Value::Value(inner) => *inner,
                value => value,
            };
            u32::try_from(inner).ok()?
        }
    };
    match number {
        0 => Some(Contrast::Standard),
        1 => Some(Contrast::More),
        _ => None,
    }
}
