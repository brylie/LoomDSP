use super::*;
use kudelma_patch::Patch;
use kudelma_patch::data::PatchData;

/// What a look reads for a patch that names one file in each of these folders.
fn named(folders: &[&str]) -> Named {
    let mut named = Named::default();
    for folder in folders {
        let text = "Patch(version: 1, modules: [(id: 1, kind: \"test.data@1\", \
                    data: {\"audio\": Buffer(file: \"S.audio/a.flac\")})])";
        let mut patch = Patch::from_ron(text).unwrap();
        patch.each_data(|_, _, entry| {
            if let PatchData::Buffer(buffer) = entry {
                buffer.base = Some(Path::new(folder).into());
            }
        });
        named.add(&patch);
    }
    named
}

/// The turn of an open in `folder`, which reads there only.
fn open(looks: &Looks, folder: &str) -> Turn {
    looks.turn(Path::new(folder), &named(&[folder]), true)
}

/// The turn of an item in `folder`, which reads there only.
fn item(looks: &Looks, folder: &str) -> Turn {
    looks.turn(Path::new(folder), &named(&[folder]), false)
}

/// Starts a look in `folder`, which reads there only.
fn start(looks: &mut Looks, folder: &str) -> Started {
    looks.start(Path::new(folder), &named(&[folder]))
}

/// One look runs in a folder at a time. A dropped one is told to stop, and the next
/// waits for it.
#[test]
fn one_look_runs_in_a_folder() {
    let mut looks = Looks::default();
    let first = start(&mut looks, "a");
    assert_eq!((open(&looks, "a"), open(&looks, "b")), (Turn::Later, Turn::Now));
    assert_eq!(item(&looks, "a"), Turn::Later);
    looks.drop(first.id);
    assert!(first.stop.load(Ordering::Relaxed));
    assert_eq!(open(&looks, "a"), Turn::Behind(first.id));
    looks.ended(first.id);
    assert_eq!(open(&looks, "a"), Turn::Now);
}

/// A look that runs out of time closes the folder where it hangs, and not the one of
/// the patch, until it ends. It keeps its place among the four.
#[test]
fn a_look_that_hangs_closes_the_folder_it_reads() {
    let mut looks = Looks::default();
    let both = named(&["a", "b"]);
    let hung = looks.start(Path::new("a"), &both);
    hung.reading.enter(Path::new("b"));
    looks.time_over(hung.id);
    assert!(hung.stop.load(Ordering::Relaxed));
    assert_eq!((open(&looks, "a"), open(&looks, "b")), (Turn::Now, Turn::Never));
    assert_eq!(item(&looks, "b"), Turn::Never);
    assert_eq!(
        looks.turn(Path::new("a"), &both, true),
        Turn::Never,
        "it reads in b too"
    );
    // It may go on into another folder.
    hung.reading.enter(Path::new("c"));
    assert_eq!((open(&looks, "b"), open(&looks, "c")), (Turn::Now, Turn::Never));
    for folder in ["d", "e", "f"] {
        start(&mut looks, folder);
    }
    assert_eq!(open(&looks, "g"), Turn::Never, "four run");
    looks.ended(hung.id);
    assert_eq!((open(&looks, "c"), open(&looks, "g")), (Turn::Now, Turn::Now));
}

/// A dropped look that a newer open waited for until its time was over hangs too. One
/// that was only dropped is no reason.
#[test]
fn a_dropped_look_that_does_not_end_hangs() {
    let mut looks = Looks::default();
    let dropped = start(&mut looks, "a");
    let wanted = start(&mut looks, "b");
    looks.drop(dropped.id);
    assert_eq!(open(&looks, "a"), Turn::Behind(dropped.id));
    looks.waited_for(Path::new("a"));
    assert_eq!(open(&looks, "a"), Turn::Never);
    // Not one that something still waits for.
    looks.waited_for(Path::new("b"));
    assert_eq!(open(&looks, "b"), Turn::Later);
    assert!(!wanted.stop.load(Ordering::Relaxed));
}

/// With four looks, an open in a fifth folder fails at once. An item waits while one
/// of them goes on.
#[test]
fn an_item_waits_for_a_look_that_goes_on() {
    let mut looks = Looks::default();
    let running: Vec<Started> = ["a", "b", "c", "d"].map(|folder| start(&mut looks, folder)).into();
    for look in &running {
        assert_eq!((open(&looks, "e"), item(&looks, "e")), (Turn::Never, Turn::Later));
        looks.time_over(look.id);
    }
    assert_eq!(item(&looks, "e"), Turn::Never, "all of them hang");
}

/// An item that only dropped looks are in the way of has a time. After it, those looks
/// hang: the one in its folder, and else all of them when four run.
#[test]
fn dropped_looks_do_not_hold_an_item_for_ever() {
    let mut looks = Looks::default();
    let running: Vec<Started> = ["a", "b", "c", "d"].map(|folder| start(&mut looks, folder)).into();
    for look in &running {
        assert_eq!(item(&looks, "e"), Turn::Later);
        looks.drop(look.id);
    }
    // Which one is in the way says when its time starts again.
    let [first, .., last] = [0, 1, 2, 3].map(|at: usize| Turn::Behind(running[at].id));
    assert_eq!((item(&looks, "a"), item(&looks, "e")), (first, last));
    looks.waited_behind(Path::new("a"));
    let second = Turn::Behind(running[1].id);
    assert_eq!((item(&looks, "a"), item(&looks, "b")), (Turn::Never, second));
    looks.waited_behind(Path::new("e"));
    assert_eq!((item(&looks, "b"), item(&looks, "e")), (Turn::Never, Turn::Never));
    looks.ended(running[0].id);
    assert_eq!((item(&looks, "b"), item(&looks, "e")), (Turn::Never, Turn::Now));
}
