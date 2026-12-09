"""Tests for scripts/rename_keys.py (ADR-0076): key renames and saved-value conversion."""

import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))

import rename_keys as rk  # noqa: E402

MAPPING = {
    "loom.fx.delay": {
        "version": 2,
        "params": {"time_note": "note"},
        "values": {
            "feedback": {"scale": 0.01},
            "output": {"db_to_gain": True, "most": 3.981072},
            "note": {"add": 6},
        },
    },
    "loom.clock.transport": {"outputs": {"bar-phase": "bar_phase"}, "params": {"numerator": "beats"}},
    "loom.filter.multimode": {
        "version": 2,
        "outputs": {"lowpass": "low_pass"},
        "values": {"resonance": {"svf_resonance": True, "old_default": 0.2}},
    },
    "loom.io.midi-note": {"values": {"mode": {"voice_mode": True}}},
    "loom.io.midi-controller": {"version": 2, "values": {"source": {"bend_source": True}}},
    "loom.gate.shaper": {"version": 2, "values": {"delay_note": {"delay_note": True}}},
    "loom.role.source": {"inputs": {"pm": "phase_mod"}},
}


def rewrite(text):
    """The rewritten text, with no notes expected."""
    new, _ = rk.rewrite_text(text, MAPPING, "test")
    return new


class ReaderTests(unittest.TestCase):
    """The RON reader keeps offsets and reads every form a patch uses."""

    def test_reads_structs_tuples_maps_and_comments(self):
        text = 'Patch(\n  // a comment\n  modules: [PatchModule(id: 1, kind: "a@1", params: {"x": -1.5e-3}, position: Some((1.0, 2.0)))],\n)'
        root = rk.parse(text)
        module = root.field("modules").items[0]
        self.assertEqual(module.field("kind").value, "a@1")
        k, v = module.field("params").items[0]
        self.assertEqual((k.value, v.value), ("x", "-1.5e-3"))
        self.assertEqual(text[v.start : v.end], "-1.5e-3")

    def test_number_text_keeps_a_point(self):
        self.assertEqual(rk.number_text(1.0), "1.0")
        self.assertEqual(rk.number_text(0.55), "0.55")
        self.assertEqual(rk.number_text(0.0), "0.0")


class RenameTests(unittest.TestCase):
    """Keys follow their module's kind, wherever the patch names them."""

    def test_params_and_cable_ends_and_exposed(self):
        text = """Patch(
    modules: [
        PatchModule(id: 1, kind: "loom.clock.transport@1", params: {"numerator": 3.0}),
        PatchModule(id: 2, kind: "loom.other.thing@1", params: {"numerator": 3.0}),
    ],
    cables: [PatchCable(from: (1, "bar-phase"), to: (2, "bar-phase"))],
    exposed: [Exposed(name: "Beats", module: 1, param: "numerator")],
)"""
        new = rewrite(text)
        self.assertIn('kind: "loom.clock.transport@1", params: {"beats": 3.0}', new)
        self.assertIn('kind: "loom.other.thing@1", params: {"numerator": 3.0}', new)
        self.assertIn('from: (1, "bar_phase"), to: (2, "bar-phase")', new)
        self.assertIn('param: "beats"', new)

    def test_a_cable_to_a_slot_follows_its_role(self):
        text = """Patch(
    modules: [
        PatchModule(id: 1, kind: "loom.source.constant@1"),
        PatchModule(id: 9, kind: "loom.struct.slot@1", slot: Some(Slot(role: "loom.role.source@1", part: Some(2)))),
        PatchModule(id: 3, kind: "loom.struct.slot@1"),
    ],
    cables: [PatchCable(from: (1, "out"), to: (9, "pm")), PatchCable(from: (1, "out"), to: (3, "pm"))],
)"""
        new = rewrite(text)
        self.assertIn('to: (9, "phase_mod")', new)
        self.assertIn('to: (3, "pm")', new)

    def test_a_test_marked_old_on_purpose_keeps_its_patch(self):
        text = 'fn kept() {\n    // rename-keys: old on purpose\n    let a = r#"Patch(modules: [PatchModule(id: 1, kind: "loom.clock.transport@1", params: {"numerator": 3.0})])"#;\n}\nfn changed() {\n    let b = r#"Patch(modules: [PatchModule(id: 1, kind: "loom.clock.transport@1", params: {"numerator": 3.0})])"#;\n}\n'
        found = [body for _, _, body in rk.patch_texts("x.rs", text)]
        self.assertEqual(len(found), 1)
        self.assertIn("numerator", found[0])
        self.assertIn("fn changed", text[text.find(found[0]) - 40 :])
        bumped = rk.bump_versions('fn kept() {\n    // rename-keys: old on purpose\n    "loom.fx.delay@1";\n}\nfn changed() {\n    "loom.fx.delay@1";\n}\n', MAPPING)
        self.assertEqual(bumped.count("loom.fx.delay@1"), 1)
        self.assertEqual(bumped.count("loom.fx.delay@2"), 1)

    def test_the_guard_passes_a_test_marked_old_on_purpose(self):
        import io

        kept = 'fn kept() {\n    // rename-keys: old on purpose\n    "loom.fx.delay@1";\n}\n'
        out = io.StringIO()
        self.assertFalse(rk.guard({"x.rs": kept}, MAPPING, out), out.getvalue())
        changed = 'fn changed() {\n    "loom.fx.delay@1";\n}\n'
        self.assertTrue(rk.guard({"x.rs": kept + changed}, MAPPING, io.StringIO()))

    def test_a_nested_subpatch_maps_its_own_ids(self):
        text = """Patch(
    subpatches: {
        "inner": SubPatch(
            modules: [PatchModule(id: 1, kind: "loom.filter.multimode@1")],
            cables: [PatchCable(from: (1, "lowpass"), to: (2, "in"))],
        ),
    },
    modules: [PatchModule(id: 1, kind: "loom.other.thing@1")],
    cables: [PatchCable(from: (1, "lowpass"), to: (2, "in"))],
)"""
        new = rewrite(text)
        self.assertEqual(new.count('"low_pass"'), 1)
        self.assertIn('kind: "loom.filter.multimode@2"', new)


class ValueTests(unittest.TestCase):
    """Values convert once, on a module below the mapping's version."""

    DELAY = 'Patch(modules: [PatchModule(id: 7, kind: "loom.fx.delay@1", params: {"time_note": 4.0, "feedback": 55.0, "output": -6.0, "mix": 0.4}, ranges: {"feedback": (0.0, 100.0)})])'

    def test_shares_trims_and_lists_convert_and_the_version_goes_up(self):
        new = rewrite(self.DELAY)
        self.assertIn('"loom.fx.delay@2"', new)
        self.assertIn('"note": 10.0', new)
        self.assertIn('"feedback": 0.55', new)
        self.assertIn('"output": 0.501187', new)
        self.assertIn('"mix": 0.4', new)
        self.assertIn('"feedback": (0.0, 1.0)', new)

    def test_a_rerun_changes_nothing(self):
        once = rewrite(self.DELAY)
        self.assertEqual(rewrite(once), once)

    def test_svf_resonance_keeps_its_damping(self):
        new = rewrite('Patch(modules: [PatchModule(id: 1, kind: "loom.filter.multimode@1", params: {"resonance": 0.5})])')
        # Old damping 2 - 1.98 * 0.5 = 1.01; new 2 * 100^-r gives r = log10(2 / 1.01) / 2.
        self.assertIn('"resonance": 0.148354', new)

    def test_an_old_default_is_written_converted(self):
        new = rewrite('Patch(modules: [PatchModule(id: 1, kind: "loom.filter.multimode@1", params: {"cutoff": 500.0})])')
        # Old damping 2 - 1.98 * 0.2 = 1.604; r = log10(2 / 1.604) / 2 = 0.0479128.
        self.assertIn('params: {"resonance": 0.0479128, "cutoff": 500.0}', new)
        new = rewrite('Patch(modules: [PatchModule(id: 1, kind: "loom.filter.multimode@1", params: {})])')
        self.assertIn('params: {"resonance": 0.0479128}', new)
        self.assertEqual(rewrite(new), new)
        new = rewrite('Patch(modules: [PatchModule(id: 1, kind: "loom.filter.multimode@1", position: None)])')
        self.assertIn('kind: "loom.filter.multimode@2", params: {"resonance": 0.0479128}, position: None', new)
        self.assertEqual(rewrite(new), new)

    def test_a_value_past_the_new_top_is_listed(self):
        text = self.DELAY.replace('"output": -6.0', '"output": 18.0')
        _, notes = rk.rewrite_text(text, MAPPING, "test")
        self.assertTrue(any("above the top" in n for n in notes), notes)
        _, notes = rk.rewrite_text(self.DELAY, MAPPING, "test")
        self.assertEqual(notes, [])

    def test_voice_mode_splits(self):
        text = 'Patch(modules: [PatchModule(id: 1, kind: "loom.io.midi-note@1", params: {"voices": 8.0, "mode": %s})])'
        self.assertIn('{"voices": 8.0}', rewrite(text % "0.0"))
        self.assertIn('{"voices": 8.0, "steal": 1.0}', rewrite(text % "1.0"))
        self.assertIn('{"voices": 8.0}', rewrite(text % "2.0"))
        self.assertIn('{"voices": 8.0, "articulation": 1.0}', rewrite(text % "3.0"))

    def test_pitch_bend_moves_to_the_bend_output(self):
        text = """Patch(
    modules: [PatchModule(id: 3, kind: "loom.io.midi-controller@1", params: {"channel": 1.0, "source": 1.0})],
    cables: [PatchCable(from: (3, "out"), to: (4, "in"))],
)"""
        new = rewrite(text)
        self.assertIn('params: {"channel": 1.0}', new)
        self.assertIn('from: (3, "bend")', new)
        after = rewrite(text.replace('"source": 1.0', '"source": 2.0'))
        self.assertIn('"source": 1.0', after)
        self.assertIn('from: (3, "out")', after)

    def test_gate_shaper_none_becomes_delay_mode_off(self):
        text = 'Patch(modules: [PatchModule(id: 1, kind: "loom.gate.shaper@1", params: {"delay_mode": 1.0, "delay_note": %s})])'
        self.assertIn('{"delay_mode": 2.0}', rewrite(text % "0.0"))
        self.assertIn('{"delay_mode": 1.0, "delay_note": 9.0}', rewrite(text % "10.0"))


class FileTests(unittest.TestCase):
    """Patch text inside Rust raw strings and Markdown fences is read too."""

    def test_rust_raw_string(self):
        text = 'let p = r#"Patch(modules: [PatchModule(id: 1, kind: "loom.clock.transport@1", params: {"numerator": 3.0})])"#;'
        new, _ = rk.rewrite_file("a.rs", text, MAPPING)
        self.assertIn('{"beats": 3.0}', new)

    def test_markdown_fence(self):
        text = 'Text\n\n```ron\nPatch(modules: [PatchModule(id: 1, kind: "loom.fx.delay@1", params: {"feedback": 50.0})])\n```\n'
        new, _ = rk.rewrite_file("a.md", text, MAPPING)
        self.assertIn('"feedback": 0.5', new)

    def test_a_kind_outside_patch_text_takes_the_new_version(self):
        self.assertEqual(rk.bump_versions('kind("loom.fx.delay@1")', MAPPING), 'kind("loom.fx.delay@2")')
        self.assertEqual(rk.bump_versions('"loom.fx.delay@2"', MAPPING), '"loom.fx.delay@2"')


if __name__ == "__main__":
    unittest.main()
