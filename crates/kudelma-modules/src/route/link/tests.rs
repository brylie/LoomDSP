use super::*;
use kudelma_core::SlotData;
use std::sync::Arc;

/// A status line's words and whether it is a warning.
fn status(line: fn(&PanelRead<'_>) -> StatusLine, name: Option<&str>, link: Option<LinkState>) -> (String, bool) {
    let data = [name.map_or(SlotData::Empty, |name| SlotData::Text(Arc::from(name)))];
    let line = line(&read(&data, link));
    (line.text, line.warning)
}

/// A panel reading of `data` and the link state `link`.
fn read(data: &[SlotData], link: Option<LinkState>) -> PanelRead<'_> {
    PanelRead {
        displays: &[],
        params: &[],
        tempo: 120.0,
        quarters_per_bar: 4.0,
        inputs_cabled: 0,
        data,
        link,
    }
}

/// A warning's words.
fn warning(text: &str) -> (String, bool) {
    (text.to_string(), true)
}

/// A panel reading with `name` in the slot (or the default with `None`)
/// and the link state `link`.
fn words(text: fn(&PanelRead<'_>) -> String, name: Option<&str>, link: Option<LinkState>) -> String {
    let data = [name.map_or(SlotData::Empty, |name| SlotData::Text(Arc::from(name)))];
    text(&PanelRead {
        displays: &[],
        params: &[],
        tempo: 120.0,
        quarters_per_bar: 4.0,
        inputs_cabled: 0,
        data: &data,
        link,
    })
}

/// The box shows the name and nothing else, at either end, and an empty
/// name leaves it empty (routing.md, Send and receive, rule 10).
#[test]
fn the_box_shows_the_name() {
    for state in [
        LinkState::Send { receives: 3 },
        LinkState::SendTaken,
        LinkState::Joined,
        LinkState::NoSend,
    ] {
        assert_eq!(words(name_readout, Some("drums"), Some(state)), "drums", "{state:?}");
    }
    assert_eq!(
        words(name_readout, None, Some(LinkState::NoSend)),
        "send",
        "the default"
    );
    assert_eq!(words(name_readout, Some(""), Some(LinkState::NoName)), "");
}

/// The Send's status line counts its Receives in muted text, or says what
/// is wrong as a warning; its spoken line says the same (rule 10).
#[test]
fn a_send_says_its_receives() {
    let three = Some(LinkState::Send { receives: 3 });
    assert_eq!(
        status(send_status, Some("drums"), three),
        ("3 Receives".to_string(), false)
    );
    let one_line = status(send_status, Some("bus"), Some(LinkState::Send { receives: 1 }));
    assert_eq!(one_line, ("1 Receive".to_string(), false));
    assert_eq!(words(send_spoken, Some("drums"), three), "Send drums: 3 receives");
    let one = Some(LinkState::Send { receives: 1 });
    assert_eq!(words(send_spoken, Some("bus"), one), "Send bus: 1 receive");
    let none = Some(LinkState::Send { receives: 0 });
    assert_eq!(status(send_status, None, none), warning("No Receive with this name"));
    assert_eq!(words(send_spoken, None, none), "Send send: no Receive with this name");
    let taken = Some(LinkState::SendTaken);
    assert_eq!(
        status(send_status, Some("drums"), taken),
        warning("Another Send uses this name")
    );
    assert_eq!(
        words(send_spoken, Some("drums"), taken),
        "Send drums: another Send uses this name"
    );
    let nameless = Some(LinkState::NoName);
    assert_eq!(status(send_status, Some(""), nameless), warning("No name"));
    assert_eq!(words(send_spoken, Some(""), nameless), "Send: no name");
}

/// The Receive's status line says it has no Send, and nothing while
/// joined (rule 10).
#[test]
fn a_receive_says_when_it_has_no_send() {
    let joined = Some(LinkState::Joined);
    assert_eq!(status(receive_status, Some("drums"), joined), (String::new(), false));
    assert_eq!(words(receive_spoken, Some("drums"), joined), "Receive drums");
    let missing = Some(LinkState::NoSend);
    assert_eq!(
        status(receive_status, Some("drums"), missing),
        warning("No Send with this name")
    );
    assert_eq!(
        words(receive_spoken, Some("drums"), missing),
        "Receive drums: no Send with this name"
    );
    assert_eq!(
        status(receive_status, Some(""), Some(LinkState::NoName)),
        warning("No name")
    );
}
