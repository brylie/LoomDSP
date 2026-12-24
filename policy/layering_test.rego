# Tests for policy/layering.rego: each rule with a passing and a failing case.
package layering_test

import data.layering

layers := {
	"ui": ["kudelma-ui"],
	"engine": ["kudelma-core"],
	"portable": {"kudelma-core": ["kudelma-rt"]},
}

deny_for(crates) := r if {
	r := layering.deny with input as {"crates": crates} with data.layers as layers
}

deps(normal, dev) := {"normal": normal, "build": [], "dev": dev}

test_allowed_dependencies_pass if {
	count(deny_for({"kudelma-core": deps(["kudelma-rt"], ["kudelma-ui"])})) == 0
}

test_engine_on_ui_is_denied if {
	some msg in deny_for({"kudelma-core": deps(["kudelma-rt", "kudelma-ui"], [])})
	contains(msg, "kudelma-core depends on kudelma-ui")
}

test_new_portable_dependency_is_denied if {
	some msg in deny_for({"kudelma-core": deps(["kudelma-rt", "parking_lot"], [])})
	contains(msg, "now depends on parking_lot")
}

test_other_crates_may_add_dependencies if {
	count(deny_for({"kudelma-app": deps(["kudelma-ui", "anything"], [])})) == 0
}
