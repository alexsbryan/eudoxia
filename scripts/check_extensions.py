#!/usr/bin/env python3
"""Watch independent behavioral controls fail on compiled, isolated fault plants."""
from pathlib import Path
import os
import shutil
import subprocess
import sys
import tomllib

root = Path(__file__).resolve().parent.parent
temporary = root / "target"
# A person's Removes of their own keys voiding each other: each exit judged
# against every other, so a back-dated Remove of its remover by a removed
# device puts it back.
dispute = ("community/src/history.rs", ".get_or_init(|| self.exits(&resolution.cuts, &resolution.support))",
           ".get_or_init(|| {\n                let all = self.exits(&resolution.cuts, &resolution.support);\n"
           "                let voided: BTreeSet<_> = (all.iter())\n"
           "                    .filter(|e| self.allowed_by_exits(&e.by, &all, &resolution.support).is_err())\n"
           "                    .map(|e| e.by.clone())\n                    .collect();\n"
           "                all.into_iter().filter(|e| !voided.contains(&e.by)).collect()\n            })")
plants = [
    ("native source identity", "src/derivation.rs", ".find(|f| f.source == *reference)", ".find(|f| f.source.digest == reference.digest)",
     "scale_cached_interpretations_and_native_source_names_are_not_clock_identity"),
    ("owner refusal", "src/derivation.rs", "Some(FactState::Refused(r)) => refused = Some(r.clone()),",
     "Some(FactState::Refused(_)) => (),", "b05_independent_standing_owners_audiences_and_structural_coverage"),
    ("missing source", "src/derivation.rs", "if !missing.sources.is_empty()", "if false && !missing.sources.is_empty()",
     "b01_sources_not_display_time_or_carrier_determine_counted_effects"),
    ("narrowing", "src/derivation.rs", "if !parent.covers(&step.scope, delegated)", "if false && !parent.covers(&step.scope, delegated)",
     "b06_narrow_native_delegation_cannot_fall_back_or_leak_credentials"),
    ("exact admission", "src/derivation.rs", "if exact != effect.fingerprint()", "if false && exact != effect.fingerprint()",
     "b08_historical_admission_binds_effect_sources_issuer_and_purpose"),
    ("historical/live separation", "src/derivation.rs", "if purpose != Purpose::HistoricalAdmission", "if false && purpose != Purpose::HistoricalAdmission",
     "b08_historical_admission_binds_effect_sources_issuer_and_purpose"),
    ("expiry", "src/derivation.rs", "if when.covered_by(interval)", "if when.covered_by(interval) || when.earliest() >= interval.until()",
     "b09_continuation_is_linear_and_rechecks_current_rights_not_old_records"),
    ("admission whole interval", "src/profile.rs", "interval.covers(window)", "interval.contains(window.from())",
     "historical_native_witness_can_attest_a_window_without_inventing_an_instant"),
    ("continuation deadline", "src/scaffold.rs", "> i64::from(self.contract.recheck_within)", "> i64::MAX",
     "b09_continuation_is_linear_and_rechecks_current_rights_not_old_records"),
    ("cached interpretation deadline", "src/profile.rs", "&& at >= deadline", "&& false && at >= deadline",
     "cached_authority_must_be_reinterpreted_at_its_declared_transition_boundary"),
    ("exact profile effect", "src/derivation.rs", "is_some_and(|f| f != effect.fingerprint())", "is_some_and(|f| false && f != effect.fingerprint())",
     "b11_activation_executes_accepted_bytes_and_surfaces_first_version_conflict"),
    ("profile actor", "src/derivation.rs", "if !policy.actor_matches(effect.exercise().credential())", "if false && !policy.actor_matches(effect.exercise().credential())",
     "visitor_scope_and_profile_specific_refusals_need_no_new_kernel_branch"),
    ("last slot", "tests/profiles/resource.rs", "if s.held >= s.capacity", "if false && s.held >= s.capacity",
     "b10_last_slot_is_atomic_and_failures_release_the_owned_reservation"),
    ("constitutional freeze", "tests/profiles/constitution.rs", "if !conflicts.is_empty()", "if false && !conflicts.is_empty()",
     "b04_genuine_forks_freeze_without_restoring_a_keeper"),
    ("bare Admit", "tests/profiles/constitution.rs", "let Some(invite) = invite else {\n                    return Err(Outcome::Refused);",
     "let Some(invite) = invite else {\n                    return Ok(());", "b03_join_link_leave_and_cut_are_one_constitutional_interpretation"),
    ("sticky cross-operation constraint", "tests/profiles/constitution.rs", "if *as_app\n", "if false && *as_app\n",
     "b13_sticky_cross_operation_history_is_not_erased_by_stop_or_code_change"),
]

cases = [(label, name, needle, replacement, "extensions", test) for label, name, needle, replacement, test in plants]
cases += [
    ("profile operations cannot erase classified app authority", "src/context.rs", "Subject::None, _) => Ok(()),\n                _ => Err(Invalid::Context),", "Subject::None, _) => Ok(()),\n                _ => Ok(()),", "profile_requests", "custom_meaning_cannot_erase_classification_or_mix_a_classified_resource"),
    ("canon raw source identity before lossy dedup", "src/canon.rs", "Act::new(act.kind.clone(), act.ts_unix, act.actor.clone()).id != act.id", "false", "canon_sources", "rewritten_content_id_is_not_an_authenticated_source"),
    ("canon signature variants before lossy dedup", "src/canon.rs", ".is_some_and(|old| *old != value)", ".is_some_and(|old| false && *old != value)", "canon_sources", "conflicting_signature_variants_cannot_be_lost_by_short_id_deduplication"),
    ("a seat the house took back still signs", "src/canon.rs", "g.held_at(at) && g.scope.covers(&binding.scope)", "g.scope.covers(&binding.scope)", "canon_seats", "the_houses_majority_takes_back_a_seat_it_gave_over_its_holders_no"),
    ("canon full pin not short ID", "src/canon.rs", "digest: pin.as_bytes().to_vec(),", "digest: grant.act.as_str().as_bytes().to_vec(),", "canon_sources", "canonical_full_pins_and_exact_duplicates_survive_before_short_id_log_construction"),
    ("native verification precedes semantic projection", "src/statement.rs", "k.verify_strict(message, &s).is_err()", "false && k.verify_strict(message, &s).is_err()", "statement", "invalid_signature_never_reaches_semantic_projection_or_the_resource"),
    ("raw bytes never expand to integer frames", "src/encoding.rs", "self.bytes(8, b);", "self.number(6,b.len() as u64); for byte in b {self.number(3,u64::from(*byte));}", "lib", "encoding::tests::raw_body_has_one_length_frame_not_one_integer_frame_per_byte"),
    ("compound frame declared length", "src/encoding.rs", "if self.left == 0 && !self.key", "if !self.key", "lib", "encoding::tests::unknown_lengths_floats_and_misdeclared_counts_are_not_silent_encodings"),
    ("ingress target is not a request claim", "src/context.rs", "|| r.resource != i.resource", "|| false && r.resource != i.resource", "actors", "a_target_substitution_is_stopped_by_ingress"),
    ("same-person sessions retain ingress identity", "src/context.rs", "if r.actor != i.actor {\n            return Err(IngressMismatch::Actor);", "if false && r.actor != i.actor {\n            return Err(IngressMismatch::Actor);", "actors", "two_same_person_sessions_are_not_the_same_authenticated_ingress"),
    ("classified required owner set", "src/derivation.rs", "if let Some(required) = required {", "if let Some(required) = None::<BTreeSet<Owner>> {", "actors", "a_classified_operation_cannot_omit_the_person_owner_from_its_policy_set"),
    ("class restriction", "src/identity.rs", "return Err(ContextFailure::ClassDenied);", "let _ = app.class();", "identities", "every_allowed_class_operation_reaches_the_real_owner_but_the_other_pair_does_not"),
    ("resource family", "src/context.rs", "if !V::targets(operation, definition) {", "if false && !V::targets(operation, definition) {", "identities", "wrong_family_other_apps_part_and_other_group_fail_even_with_explicit_standing"),
    ("own part", "src/identity.rs", ".is_some_and(|id| id != app.identity())", ".is_some_and(|id| false && id != app.identity())", "identities", "wrong_family_other_apps_part_and_other_group_fail_even_with_explicit_standing"),
    ("resource realm", "src/context.rs", ".and_then(V::group)\n        .is_some_and(|realm| realm != group)", ".and_then(V::group)\n        .is_some_and(|realm| false && realm != group)", "identities", "wrong_family_other_apps_part_and_other_group_fail_even_with_explicit_standing"),
    ("context needs", "src/identity.rs", "if !app && !resource && !operation", "if !app || !resource || !operation", "identities", "a_key_only_exercise_never_decides_a_class"),
    ("legacy Tree cannot alias a classified ID", "src/profile.rs", "if root.is_classified() || resource.is_classified()", "if false && (root.is_classified() || resource.is_classified())", "identities", "legacy_tree_labels_cannot_cover_classified_resource_identities"),
    ("class is hashed into authority and origin", "src/identity.rs", "e.byte(V::class_tag(class));", "e.byte(0);", "identities", "independent_identity_and_full_origin_vectors_are_not_json_hashes"),
    ("invalid prefix cannot buy signature work on a suffix", "src/derivation.rs", "let mut proofs = steps(basis, policy, supplied)?;", "let mut proofs = steps(basis, policy, supplied)?.collect::<Vec<_>>().into_iter();", "adversarial", "invalid_prefix_does_not_force_verification_of_an_attackers_suffix"),
    ("stream checks cannot replay a POST", "tests/svrngs_use_lifecycle.rs", "s.checks += 1;", "s.checks += 1; s.starts.push(b\"duplicate POST\".to_vec());", "svrngs_use_lifecycle", "a_post_is_forwarded_once_and_idle_checks_keep_one_original_slot"),
    ("stream checks retain the original slot", "tests/svrngs_use_lifecycle.rs", "s.checks += 1;", "s.checks += 1; s.stage = Stage::Closed;", "svrngs_use_lifecycle", "a_post_is_forwarded_once_and_idle_checks_keep_one_original_slot"),
    ("future-only Stop is not active cancellation", "tests/svrngs_use_lifecycle.rs", "Stage::Streaming(*use_id) {\n                    FactState::Established", "Stage::Streaming(*use_id) {\n                    match inputs.choice {Choice::Yes => FactState::Established,Choice::Stop => FactState::Refused(Reason::Profile(id(\"stopped\")))}", "svrngs_use_lifecycle", "the_existing_future_only_stop_rule_is_not_silently_changed_to_cancellation"),
    # Named ceilings (tests/bounds.rs, tests/encoding.rs): each law and the fault that breaks it.
    ("a child's ceiling above its parent's is not wider", "src/profile.rs", "c <= ceiling", "true", "bounds", "a_child_ceiling_above_its_parents_is_a_wider_grant"),
    ("a ceiling is inherited by leaving it out", "src/profile.rs", ".is_some_and(|c| c <= ceiling)", ".is_none_or(|c| c <= ceiling)", "bounds", "a_child_that_drops_its_parents_ceiling_is_a_wider_grant"),
    ("a child may not add a ceiling", "src/profile.rs", "is_some_and(|c| c <= ceiling)\n            })\n", "is_some_and(|c| c <= ceiling)\n            })\n            && child.bounds.keys().all(|k| self.bounds.contains_key(k))\n", "bounds", "a_child_may_add_a_ceiling_its_parent_lacks"),
    ("an amount at its ceiling is over it", "src/derivation.rs", "amount <= ceiling", "amount < ceiling", "bounds", "an_amount_above_the_final_ceiling_is_refused_with_its_limit_and_the_ceiling_is_inclusive"),
    ("no amount is over its ceiling", "src/derivation.rs", "amount <= ceiling", "true", "bounds", "an_amount_above_the_final_ceiling_is_refused_with_its_limit_and_the_ceiling_is_inclusive"),
    ("the root's ceiling is judged, not the chain's last", "src/derivation.rs", "self.root\n            .approve(&self.scope, effect, self.trace, self.grants)", "{\n            let root = self.root.scope.clone();\n            self.root.approve(&root, effect, self.trace, self.grants)\n        }", "bounds", "the_ceiling_judged_and_reported_is_the_chains_last_not_its_roots"),
    ("an unstated amount is passed over", "src/derivation.rs", "None => {\n                    unstated.insert(key.clone());\n                }", "None => continue,", "bounds", "an_unstated_bounded_amount_never_permits_and_is_named_as_needed"),
    ("an amount no ceiling names is over", "src/derivation.rs", "let mut unstated = BTreeSet::new();", "if let Some(key) = e.amounts().keys().find(|k| !scope.bounds.contains_key(*k)) {\n            return Err(Failure::Refused(Reason::Exceeds { key: key.clone(), limit: 0 }));\n        }\n        let mut unstated = BTreeSet::new();", "bounds", "an_amount_no_ceiling_names_is_ignored"),
    ("a standing owner's ceiling is skipped", "src/derivation.rs", "for (key, &ceiling) in &scope.bounds {", "for (key, &ceiling) in scope.bounds.iter().filter(|_| !grants.is_empty()) {", "bounds", "a_standing_owners_ceiling_binds_with_no_chain"),
    ("a lease's next unit is not held to the lowered ceiling", "src/derivation.rs", "amount <= ceiling", "true", "bounds", "a_continuing_lease_keeps_its_amount_and_a_lowered_ceiling_refuses_the_next_unit"),
    ("an effect's fingerprint leaves out its amounts", "src/context.rs", '#[serde(skip_serializing_if = "BTreeMap::is_empty")]', "#[serde(skip)]", "bounds", "the_effect_fingerprint_and_its_record_carry_the_amount"),
    ("a request's amounts are not bound by the ingress", "src/context.rs", "\n            || r.amounts != i.amounts", "", "bounds", "a_wire_descriptor_stating_amounts_the_guard_did_not_measure_never_derives"),
    ("one owner's approval stands for two", "src/derivation.rs", "|| approvals.len() != basis.policies().len()", "", "bounds", "with_two_owners_the_lower_ceiling_decides_and_each_reports_its_own"),
    ("empty ceilings write a field", "src/profile.rs", '#[serde(default, skip_serializing_if = "BTreeMap::is_empty")]', "#[serde(default)]", "encoding", "a_basis_with_and_without_ceilings_matches_the_independent_producer"),
    ("empty amounts write a field", "src/context.rs", '#[serde(skip_serializing_if = "BTreeMap::is_empty")]', "", "encoding", "a_request_effect_with_and_without_amounts_matches_the_independent_producer"),
    ("reservation resource identity", "tests/svrngs_use_lifecycle.rs", "Rc::ptr_eq(&self.owner.service, &owner.service)\n            && self.owner.resource == owner.resource\n            && ", "", "svrngs_use_lifecycle", "a_pending_reservation_for_another_lend_cannot_satisfy_this_lends_condition"),
    # The community profile's own package (community/), run from a copy of it.
    ("a reader never writes the group's record", "community/src/vocabulary.rs", "(Class::Connector, AppendRecord | CorrectRecord) => false,", "(Class::Connector, AppendRecord | CorrectRecord) => true,", "vocabulary", "every_class_and_operation_pair_is_decided_as_listed"),
    ("another person's owned row is not written", "community/src/db.rs", "Change::Write => Verdict::Refused(Why::NotTheirs),", "Change::Write => Verdict::Taken,", "db", "an_owned_row_changes_only_by_its_person_s_devices"),
    ("an owned row's key is text of exact bytes", "community/src/db.rs", "(key.kind == Type::Text).then(", "true.then(", "db", "a_key_is_its_person_s_only_as_text_of_exactly_its_bytes"),
    ("a standing person's row is not deleted", "community/src/db.rs", "Change::Delete if gone(record, owner) => Verdict::Taken,", "Change::Delete => Verdict::Taken,", "db", "a_removed_person_s_rows_take_deletes_from_any_member"),
    ("a set waits for its signer's binding", "community/src/db.rs", "if record.person_of(signer).is_some() {", "if true {", "db", "a_removed_device_s_sets_are_taken_like_any_device_s"),
    ("a removed device's sets are taken", "community/src/db.rs", "if record.person_of(signer).is_some() {", "if record.cut(signer) {\n        Verdict::Refused(Why::NotTheirs)\n    } else if record.person_of(signer).is_some() {", "db", "a_removed_device_s_sets_are_taken_like_any_device_s"),
    ("a Remove never turns a taken set", "community/src/db.rs", "if record.person_of(signer).is_some() {", "if record.cut(signer) {\n        Verdict::Refused(Why::NotTheirs)\n    } else if record.person_of(signer).is_some() {", "db", "no_verdict_turns_as_removes_arrive"),
    ("a Remove never turns a taken row", "community/src/db.rs", "_ if owner == person => Verdict::Taken,", "_ if owner == person && !record.cut(signer) => Verdict::Taken,", "db", "no_verdict_turns_as_removes_arrive"),
    ("every order ends alike: no set refused once taken", "community/src/db.rs", "if record.person_of(signer).is_some() {", "if record.cut(signer) {\n        Verdict::Refused(Why::NotTheirs)\n    } else if record.person_of(signer).is_some() {", "db", "every_order_of_the_removes_and_sets_ends_alike"),
    ("every order ends alike: no row refused once taken", "community/src/db.rs", "_ if owner == person => Verdict::Taken,", "_ if owner == person && !record.cut(signer) => Verdict::Taken,", "db", "every_order_of_the_removes_and_sets_ends_alike"),
    ("a binding a cut retracts is not its person's key", "community/src/db.rs", "m.first == person && !self.retracted().contains(*key)", "m.first == person", "db", "a_key_bound_past_a_cut_s_reach_leaves_a_taken_delete_taken"),
    ("a cut counts once the record holds what it names", "community/src/history.rs", "reach.missing.is_empty()", "true", "db", "a_delete_waits_while_a_cut_names_a_line_the_record_lacks"),
    ("a person's own Remove is not the office's cut", "community/src/db.rs", "self.cuts().contains_key(device)", "self.cuts().contains_key(device) || self.out().get(device).is_some_and(|(_, own)| *own)", "db", "a_person_s_own_remove_holds_a_delete_until_the_office_cuts_that_key"),
    ("no verdict turns: a retracted binding", "community/src/db.rs", "m.first == person && !self.retracted().contains(*key)", "m.first == person", "db", "no_verdict_turns_as_more_of_a_removed_person_s_history_arrives"),
    ("no verdict turns: a cut's unheld reach", "community/src/history.rs", "reach.missing.is_empty()", "true", "db", "no_verdict_turns_as_more_of_a_removed_person_s_history_arrives"),
    ("no verdict turns: a person's own Remove", "community/src/db.rs", "self.cuts().contains_key(device)", "self.cuts().contains_key(device) || self.out().get(device).is_some_and(|(_, own)| *own)", "db", "no_verdict_turns_as_more_of_a_removed_person_s_history_arrives"),
    ("removal wins: a back-dated Remove of its remover", *dispute, "exits", "a_device_its_person_removed_stays_out_after_a_back_dated_remove_of_its_remover"),
    ("removal wins: two concurrent leaves", *dispute, "exits", "two_concurrent_leaves_leave_every_key_of_their_person_out"),
    ("removal wins: a remover the keeper cut", *dispute, "exits", "a_device_removed_by_a_device_the_keeper_cut_stays_out_after_removing_it"),
    ("removal wins: no own removal undone as lines arrive", *dispute, "exits", "no_key_a_person_s_own_remove_took_out_stands_again_as_more_arrives"),
    ("an exit's verdict reads no other exit", "community/src/history.rs", "if matches!(op.act, Act::Remove { .. }) && self.exit(id).is_ok() {", "if false {", "exits", "a_device_its_person_removed_stays_out_after_a_back_dated_remove_of_its_remover"),
    ("the office's cut retracts an exit its signer made", "community/src/history.rs", ".filter(|_| self.allowed_by_cuts(id, cuts, power).is_ok())", "", "exits", "a_keeper_s_cut_holds_against_the_cut_device_s_back_dated_removes"),
    ("a socket beside the chosen process is not approved", "community/src/binding.rs", "if !on.iter().all(|s| s.holders.iter().any(within)) {", "if false && !on.iter().all(|s| s.holders.iter().any(within)) {", "binding", "an_approval_is_the_sockets_read_or_why_none_is"),
    ("a stopped selection is not approved", "community/src/binding.rs", "if *now != Some(*start) {", "if now.is_none() {", "binding", "an_approval_is_the_sockets_read_or_why_none_is"),
    ("cgroups: a socket outside the chosen cgroups is not approved", "community/src/binding.rs", "if !on.iter().all(made) {", "if false && !on.iter().all(made) {", "binding", "a_job_s_cgroups_chosen_approve_only_every_socket_made_in_them"),
    ("cgroups: a socket with no cgroup read is not approved", "community/src/binding.rs", "s.cgroup.is_some_and(|c| cgroups.contains(&c))", "s.cgroup.is_none_or(|c| cgroups.contains(&c))", "binding", "a_job_s_cgroups_chosen_approve_only_every_socket_made_in_them"),
    ("cgroups: only the sockets on the address are judged", "community/src/binding.rs", "if !on.iter().all(made) {", "if !read.sockets.iter().all(|s| made(&s)) {", "binding", "a_job_s_cgroups_chosen_approve_only_every_socket_made_in_them"),
    ("another listener's cookie is not carried", "community/src/binding.rs", "let by_id = |s: &Socket| now.lasting && approved.sockets.contains(&s.id);", "let by_id = |_: &Socket| now.lasting;", "binding", "a_connection_is_carried_only_to_what_was_approved"),
    ("an accept in another cgroup is not carried", "community/src/binding.rs", "Took::Cgroup(cgroup) if approved.cgroups.contains(cgroup) => Ok(()),", "Took::Cgroup(_) => Ok(()),", "binding", "a_connection_is_carried_only_to_what_was_approved"),
    ("an acceptor's parents are read, not it alone", "community/src/binding.rs", "Took::Lineage(up) if up.iter().any(|p| approved.processes.contains(p)) => Ok(()),", "Took::Lineage(up) if up.first().is_some_and(|p| approved.processes.contains(p)) => Ok(()),", "binding", "a_connection_is_carried_only_to_what_was_approved"),
    ("a socket no holder of which is read is unjudged", "community/src/binding.rs", "let seen = unapproved.map(|s| !connecting(s) && (now.lasting || !s.holders.is_empty()));", "let seen = unapproved.map(|_| true);", "binding", "a_connection_is_carried_only_to_what_was_approved"),
    ("a lend is reached where an approved socket listens", "community/src/binding.rs", "read.sockets.iter().filter(takes).collect()", "read.sockets.iter().collect()", "binding", "the_carrier_reaches_a_lend_at_an_address_an_approved_socket_listens_on"),
    ("a held approval carries nothing", "community/src/binding.rs", "if approved.held || approved.boot != now.boot {", "if approved.boot != now.boot {", "binding", "something_not_approved_once_seen_holds_until_approved_again"),
    ("a waiting server end is carried while all is approved", "community/src/binding.rs", "Took::Datagram | Took::Flow { .. } | Took::Waiting => Ok(()),", "Took::Datagram | Took::Flow { .. } => Ok(()),\n            Took::Waiting => Err(Held::Another),", "binding", "a_server_end_waiting_on_the_first_bytes_is_carried_while_all_is_approved"),
    ("only a socket taking what is sent holds a lend", "community/src/binding.rs", "read.sockets.iter().filter(takes).collect()", "read.sockets.iter().collect()", "binding", "only_a_socket_that_takes_what_the_carrier_sends_holds_a_lend"),
    ("a dual socket takes IPv4's", "community/src/binding.rs", "let every = at.is_ipv4() == to.is_ipv4() || s.dual && to.is_ipv4();", "let every = at.is_ipv4() == to.is_ipv4();", "binding", "a_dual_socket_takes_what_is_sent_to_127_0_0_1"),
    ("missing: no approval is not carried", "community/src/binding.rs", "let approved = approved.ok_or(Held::Unapproved)?;", "let Some(approved) = approved else {\n        return Ok(());\n    };", "binding", "missing_evidence_is_refused"),
    ("missing: an unread holder is not carried", "community/src/binding.rs", "Some(false) => Err(Held::Unjudged),", "Some(false) => Ok(()),", "binding", "missing_evidence_is_refused"),
    ("missing: nothing there is not carried", "community/src/binding.rs", "_ if on.is_empty() => Err(Held::Empty),", "", "binding", "missing_evidence_is_refused"),
    ("stale: another boot is not carried", "community/src/binding.rs", "if approved.held || approved.boot != now.boot {", "if approved.held {", "binding", "stale_evidence_is_refused"),
    ("stale: a chosen process started again is not approved", "community/src/binding.rs", "if *now != Some(*start) {", "if now.is_none() {", "binding", "stale_evidence_is_refused"),
    ("stale: a holder's start is compared", "community/src/binding.rs", "let by_holder = |s: &Socket| !now.lasting && !s.holders.is_disjoint(&approved.processes);", "let by_holder = |s: &Socket| !now.lasting && s.holders.iter().any(|h| approved.processes.iter().any(|p| p.0 == h.0));", "binding", "stale_evidence_is_refused"),
    ("mismatched: another cookie is not carried", "community/src/binding.rs", "let by_id = |s: &Socket| now.lasting && approved.sockets.contains(&s.id);", "let by_id = |_: &Socket| now.lasting;", "binding", "mismatched_evidence_is_refused"),
    ("mismatched: another cgroup is not carried", "community/src/binding.rs", "Took::Cgroup(cgroup) if approved.cgroups.contains(cgroup) => Ok(()),", "Took::Cgroup(_) => Ok(()),", "binding", "mismatched_evidence_is_refused"),
    ("mismatched: another holder is not carried", "community/src/binding.rs", "let by_holder = |s: &Socket| !now.lasting && !s.holders.is_disjoint(&approved.processes);", "let by_holder = |s: &Socket| !now.lasting && !s.holders.is_empty();", "binding", "mismatched_evidence_is_refused"),
    ("mismatched: another acceptor is not carried", "community/src/binding.rs", "Took::Lineage(up) if up.iter().any(|p| approved.processes.contains(p)) => Ok(()),", "Took::Lineage(_) => Ok(()),", "binding", "mismatched_evidence_is_refused"),
    ("mismatched: a chosen process holding none is not approved", "community/src/binding.rs", "if !on.iter().all(|s| s.holders.iter().any(within)) {", "if false && !on.iter().all(|s| s.holders.iter().any(within)) {", "binding", "mismatched_evidence_is_refused"),
    ("uncovered: a check reads only what covers the approved address", "community/src/binding.rs", "let on = on(now, approved.at);", "let on: Vec<&Socket> = now.sockets.iter().collect();", "binding", "a_dial_address_no_approved_socket_covers_is_refused"),
    ("uncovered: an approval needs a socket covering this computer's address", "community/src/binding.rs", ".ok_or(Refused::Elsewhere(first.at))?;", ".unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));", "binding", "a_dial_address_no_approved_socket_covers_is_refused"),
    ("lasting: a socket with no cgroup is kept with its holders", "community/src/binding.rs", "let named = on.iter().filter(|s| !read.lasting || s.cgroup.is_none());", "let named = on.iter().filter(|_| !read.lasting);", "binding", "a_lasting_socket_with_no_cgroup_is_approved_by_its_id_and_its_acceptor_by_its_holders"),
    ("lasting: a socket is approved by its id, not its holder", "community/src/binding.rs", "let by_holder = |s: &Socket| !now.lasting && !s.holders.is_disjoint(&approved.processes);", "let by_holder = |s: &Socket| !s.holders.is_disjoint(&approved.processes);", "binding", "a_lasting_socket_with_no_cgroup_is_approved_by_its_id_and_its_acceptor_by_its_holders"),
    ("lasting: another socket's id is not carried", "community/src/binding.rs", "let by_id = |s: &Socket| now.lasting && approved.sockets.contains(&s.id);", "let by_id = |_: &Socket| now.lasting;", "binding", "a_lasting_socket_with_no_cgroup_is_approved_by_its_id_and_its_acceptor_by_its_holders"),
    ("lasting: another boot is not carried", "community/src/binding.rs", "if approved.held || approved.boot != now.boot {", "if approved.held {", "binding", "a_lasting_socket_with_no_cgroup_is_approved_by_its_id_and_its_acceptor_by_its_holders"),
    ("lasting: an acceptor's parents are read, not it alone", "community/src/binding.rs", "Took::Lineage(up) if up.iter().any(|p| approved.processes.contains(p)) => Ok(()),", "Took::Lineage(up) if up.first().is_some_and(|p| approved.processes.contains(p)) => Ok(()),", "binding", "a_lasting_socket_with_no_cgroup_is_approved_by_its_id_and_its_acceptor_by_its_holders"),
    ("lasting: another account's acceptor is not carried", "community/src/binding.rs", "Took::Lineage(up) if up.iter().any(|p| approved.processes.contains(p)) => Ok(()),", "Took::Lineage(_) => Ok(()),", "binding", "a_lasting_socket_with_no_cgroup_is_approved_by_its_id_and_its_acceptor_by_its_holders"),
    ("as before: a socket with its cgroup is not kept with its holders", "community/src/binding.rs", "let named = on.iter().filter(|s| !read.lasting || s.cgroup.is_none());", "let named = on.iter().filter(|_| true);", "binding", "a_read_judged_as_before_decides_as_before"),
    ("as before: a socket of one read is judged by its holders", "community/src/binding.rs", "let by_holder = |s: &Socket| !now.lasting && !s.holders.is_disjoint(&approved.processes);", "let by_holder = |s: &Socket| now.lasting && !s.holders.is_disjoint(&approved.processes);", "binding", "a_read_judged_as_before_decides_as_before"),
    ("flow: a socket connected to the carrier's flow in an approved cgroup is admitted", "community/src/binding.rs", "(Some(flows), Peer::To(peer)) => flows.contains(&peer) && in_approved(s),", "(Some(_), Peer::To(_)) => false,", "binding", "a_socket_connected_to_the_carrier_s_flow_in_an_approved_cgroup_is_admitted_for_it"),
    ("flow: an unconnected socket is not admitted", "community/src/binding.rs", "(Some(flows), Peer::To(peer)) => flows.contains(&peer) && in_approved(s),", "(Some(_), Peer::Unconnected) => in_approved(s),\n        (Some(flows), Peer::To(peer)) => flows.contains(&peer) && in_approved(s),", "binding", "a_socket_unconnected_in_an_approved_cgroup_beside_a_flow_is_unjudged_till_it_connects"),
    ("flow: a socket connected elsewhere is not admitted", "community/src/binding.rs", "(Some(flows), Peer::To(peer)) => flows.contains(&peer) && in_approved(s),", "(Some(_), Peer::To(_)) => in_approved(s),", "binding", "a_socket_connected_to_the_carrier_s_flow_in_an_approved_cgroup_is_admitted_for_it"),
    ("flow: a socket in another cgroup is not admitted", "community/src/binding.rs", "s.cgroup.is_some_and(|c| approved.cgroups.contains(&c))", "s.cgroup.is_some()", "binding", "a_socket_connected_to_the_carrier_s_flow_in_an_approved_cgroup_is_admitted_for_it"),
    ("flow: a socket with no cgroup read is not admitted", "community/src/binding.rs", "s.cgroup.is_some_and(|c| approved.cgroups.contains(&c))", "s.cgroup.is_none_or(|c| approved.cgroups.contains(&c))", "binding", "a_socket_connected_to_the_carrier_s_flow_in_an_approved_cgroup_is_admitted_for_it"),
    ("flow: connected to nothing beside a flow none awaits is another's", "community/src/binding.rs", "let awaited = spare > 0 && s.peer == Peer::Unconnected && in_approved(s);\n        spare -= usize::from(awaited);", "let awaited = s.peer == Peer::Unconnected && in_approved(s);\n        spare = spare.saturating_sub(usize::from(awaited));", "binding", "a_socket_connected_to_nothing_is_unjudged_only_for_a_new_flow_awaiting_one"),
    ("flow: a new flow whose socket is connected awaits none", "community/src/binding.rs", ".filter(|f| on.iter().all(|s| s.peer != Peer::To(**f)))\n", "", "binding", "a_socket_connected_to_nothing_is_unjudged_only_for_a_new_flow_awaiting_one"),
    ("flow: a flow awaiting its socket is counted once", "community/src/binding.rs", "        spare -= usize::from(awaited);\n", "", "binding", "a_socket_connected_to_nothing_is_unjudged_only_for_a_new_flow_awaiting_one"),
    ("flow: a datagram whose flows aren't named admits no connected socket", "community/src/binding.rs", "_ => false,", "(None, Peer::To(_)) => in_approved(s),\n        _ => false,", "binding", "a_socket_connected_to_the_carrier_s_flow_in_an_approved_cgroup_is_admitted_for_it"),
    ("as before: a socket with no cgroup connected to a flow is not admitted", "community/src/binding.rs", "s.cgroup.is_some_and(|c| approved.cgroups.contains(&c))", "s.cgroup.is_none_or(|c| approved.cgroups.contains(&c))", "binding", "a_read_judged_as_before_decides_as_before"),
    ("as before: a datagram on a flow is carried as a datagram was", "community/src/binding.rs", "Took::Datagram | Took::Flow { .. } | Took::Waiting => Ok(()),", "Took::Datagram | Took::Waiting => Ok(()),\n            Took::Flow { .. } => Err(Held::Another),", "binding", "a_read_judged_as_before_decides_as_before"),
    ("unconnected: a socket between its bind and its connect is unjudged, not another's", "community/src/binding.rs", "!connecting(s) && (now.lasting || !s.holders.is_empty())", "now.lasting || !s.holders.is_empty()", "binding", "a_socket_unconnected_in_an_approved_cgroup_beside_a_flow_is_unjudged_till_it_connects"),
    ("unconnected: an unread peer is not unjudged", "community/src/binding.rs", "s.peer == Peer::Unconnected", "matches!(s.peer, Peer::Unconnected | Peer::Unread)", "binding", "a_socket_unconnected_in_an_approved_cgroup_beside_a_flow_is_unjudged_till_it_connects"),
    ("unconnected: a socket in another cgroup is not unjudged", "community/src/binding.rs", "s.peer == Peer::Unconnected && in_approved(s);", "s.peer == Peer::Unconnected;", "binding", "a_socket_unconnected_in_an_approved_cgroup_beside_a_flow_is_unjudged_till_it_connects"),
    ("unconnected: beside what isn't a datagram on the carrier's flows, not unjudged", "community/src/binding.rs", "let awaited = spare > 0 && s.peer == Peer::Unconnected && in_approved(s);\n        spare -= usize::from(awaited);", "let awaited = (spare > 0 || flows.is_none()) && s.peer == Peer::Unconnected && in_approved(s);\n        spare = spare.saturating_sub(usize::from(awaited));", "binding", "a_socket_unconnected_in_an_approved_cgroup_beside_a_flow_is_unjudged_till_it_connects"),
    ("unconnected: another program beside it is not hidden by it", "community/src/binding.rs", "match seen.max() {", "match seen.min() {", "binding", "a_socket_unconnected_in_an_approved_cgroup_beside_a_flow_is_unjudged_till_it_connects"),
    ("as before: an unconnected socket beside what isn't a flow is another's", "community/src/binding.rs", "let awaited = spare > 0 && s.peer == Peer::Unconnected && in_approved(s);\n        spare -= usize::from(awaited);", "let awaited = (spare > 0 || flows.is_none()) && s.peer == Peer::Unconnected && in_approved(s);\n        spare = spare.saturating_sub(usize::from(awaited));", "binding", "a_read_judged_as_before_decides_as_before"),
    ('vouch: an unlisted signer is refused', "community/src/lend.rs", 'Forbid, &[Vouch], not(holds("listed"))', 'Forbid, &[Vouch], any([])', "lend", "a_pass_no_listed_key_signed_is_refused"),
    ('vouch: a pass for another app is refused', "community/src/lend.rs", 'Forbid, &[Vouch], not(holds("its-app"))', 'Forbid, &[Vouch], any([])', "lend", "a_pass_naming_another_app_is_refused_though_it_reads_this_one"),
    ('vouch: a linked pass is refused', "community/src/lend.rs", 'Forbid, &[Vouch], holds("linked")', 'Forbid, &[Vouch], any([])', "lend", "a_pass_a_link_hands_on_is_refused"),
    ('vouch: a removed signer is refused', "community/src/lend.rs", 'any([holds("signer-removed"), holds("holder-removed")])', 'any([holds("holder-removed")])', "lend", "a_removed_signer_or_holder_is_refused"),
    ('vouch: a removed holder is refused', "community/src/lend.rs", 'any([holds("signer-removed"), holds("holder-removed")])', 'any([holds("signer-removed")])', "lend", "a_removed_signer_or_holder_is_refused"),
    ("vouch: a pass past its entry's longest is refused", "community/src/lend.rs", 'Condition::Before(term("latest"), term("until"))', 'any([])', "lend", "a_pass_ending_past_the_longest_its_entry_accepts_is_refused"),
    ('vouch: a lapsed pass is refused', "community/src/lend.rs", '&[Recheck, Vouch],', '&[Recheck],', "lend", "a_lapsed_pass_is_refused"),
]

# The stories of tests/scenarios.rs: one fault in the library for each law a story tells.
# A fault in src/canon.rs, and the story that exists only with that feature, are built with it.
canon_only = "a_helper_that_proposes_itself_into_a_seat_gets_nothing_until_everyone_in_it_accepts"
stories = [
    ("a withdrawn note still opens", "src/derivation.rs", "Some(FactState::Refused(r)) => refused = Some(r.clone()),", "Some(FactState::Refused(_)) => (),",
     "the_lock_checks_when_the_handle_turns_so_a_withdrawn_note_stops_opening"),
    ("an edited note is read without its signature", "src/statement.rs", "k.verify_strict(message, &s).is_err()", "false && k.verify_strict(message, &s).is_err()",
     "a_note_opens_exactly_what_it_says_and_an_edited_note_opens_nothing"),
    ("a note opens a thing it does not name", "src/derivation.rs", "|| !scope.coverage.contains(e.resource())", "",
     "a_note_opens_exactly_what_it_says_and_an_edited_note_opens_nothing"),
    ("a passed-on note may be larger", "src/derivation.rs", "if !parent.covers(&step.scope, delegated)", "if false && !parent.covers(&step.scope, delegated)",
     "a_note_can_be_passed_on_only_smaller"),
    ("a note signed by someone outside the seat", "src/derivation.rs", "&& !issuer.is_some_and(|key| issuers.contains(&key))", "&& false && !issuer.is_some_and(|key| issuers.contains(&key))",
     "a_note_can_be_passed_on_only_smaller"),
    ("one required yes is enough", "src/derivation.rs", "|| approvals.len() != basis.policies().len()", "",
     "some_doors_need_more_than_one_yes"),
    ("an unstated amount is taken as small", "src/derivation.rs", "None => {\n                    unstated.insert(key.clone());\n                }", "None => {}",
     "not_yet_is_an_answer_and_nothing_is_performed"),
    ("a receipt replays against other evidence", "src/record.rs", "|| self.evidence != evidence.fingerprint()", "",
     "a_slip_is_a_receipt_not_a_key"),
    ("a ceiling excludes its own limit", "src/derivation.rs", "Some(&amount) if amount <= ceiling => {}", "Some(&amount) if amount < ceiling => {}",
     "the_errand_runner_buys_groceries_under_80_this_week_and_nothing_else"),
    ("a ceiling lets one over through", "src/derivation.rs", "Some(&amount) if amount <= ceiling => {}", "Some(&amount) if amount <= ceiling + 1 => {}",
     "the_tricked_helper_can_lose_no_more_than_the_note_allows"),
    ("a ceiling is not compared", "src/derivation.rs", "Some(&amount) if amount <= ceiling => {}", "Some(&amount) if amount <= ceiling || amount > ceiling => {}",
     "a_ceiling_is_per_ask_unless_the_resource_counts"),
    ("a window includes its end", "src/model.rs", "self.from <= at && at < self.until", "self.from <= at && at <= self.until",
     "the_tricked_helper_can_lose_no_more_than_the_note_allows"),
    ("someone who left a seat still signs for it", "src/derivation.rs", "&& !issuer.is_some_and(|key| issuers.contains(&key))", "&& false && !issuer.is_some_and(|key| issuers.contains(&key))",
     "the_house_changes_the_book_and_the_same_ask_gets_the_new_answer"),
    ("an edited receipt replays", "src/record.rs", "if replayed != *self {", "if false && replayed != *self {",
     "someone_who_was_not_there_recomputes_every_answer_and_catches_three_lies"),
    ("a slice lets one over through", "src/derivation.rs", "Some(&amount) if amount <= ceiling => {}", "Some(&amount) if amount <= ceiling + 1 => {}",
     "a_cap_handed_out_in_slices_that_each_lock_counts_is_not_exceeded_by_any_combination"),
    ("a running job is not judged again", "src/derivation.rs", "Some(FactState::Refused(r)) => refused = Some(r.clone()),", "Some(FactState::Refused(_)) => (),",
     "a_long_job_stops_at_the_next_check_after_its_note_is_withdrawn_and_another_goes_on"),
    ("a job may go unchecked", "src/scaffold.rs", "> i64::from(self.contract.recheck_within)", "> i64::MAX",
     "a_long_job_stops_at_the_next_check_after_its_note_is_withdrawn_and_another_goes_on"),
    ("a commit under a changed book", "src/scaffold.rs", "|| current.fingerprint() != record.basis", "",
     "a_book_that_changes_between_prepare_and_commit_refuses_the_commit_and_lets_go"),
    ("a proposed holder's own signature counts", "src/derivation.rs", "&& !issuer.is_some_and(|key| issuers.contains(&key))", "&& false && !issuer.is_some_and(|key| issuers.contains(&key))",
     canon_only),
    ("whoever holds any seat signs for every seat", "src/canon.rs", "g.held_at(at) && g.scope.covers(&binding.scope)", "g.held_at(at)",
     "some_doors_need_more_than_one_yes"),
    ("someone who left a seat in the record still holds it", "src/canon.rs", "g.held_at(at) && g.scope.covers(&binding.scope)", "g.scope.covers(&binding.scope)",
     "the_house_changes_the_book_and_the_same_ask_gets_the_new_answer"),
    ("a link signed by someone who does not hold the one above", "src/derivation.rs", "if step.issuer != self.holder", "if false && step.issuer != self.holder",
     "a_chain_three_deep_stops_below_a_link_that_ends_and_nothing_falls_back"),
    ("a link outlasts the one above", "src/derivation.rs", "if !parent.covers(&step.scope, delegated)", "if false && !parent.covers(&step.scope, delegated)",
     "a_chain_three_deep_stops_below_a_link_that_ends_and_nothing_falls_back"),
    ("a note opens an operation it does not name", "src/derivation.rs", "if !scope.operations.contains(e.operation())", "if false && !scope.operations.contains(e.operation())",
     "a_helper_holding_two_peoples_notes_cannot_use_one_persons_on_the_others_thing"),
    ("one owner's yes moves both things", "src/derivation.rs", "|| approvals.len() != basis.policies().len()", "",
     "an_exchange_needs_both_owners_and_moves_both_things_or_neither"),
    ("the order of the facts reaches the record", "src/profile.rs", "facts.sort_by(|a, b| a.source.cmp(&b.source));", "",
     "the_same_ask_on_two_computers_given_the_evidence_in_another_order_gets_the_same_record"),
    ("an old copy of the book never runs out", "src/profile.rs", "&& at >= deadline", "&& false && at >= deadline",
     "a_computer_that_has_not_heard_of_a_withdrawal_still_opens_until_its_copy_is_too_old"),
    ("a frozen seat still says yes", "src/derivation.rs", "Some(FactState::Established) => (),", "Some(FactState::Established | FactState::Frozen(_)) => (),",
     "two_successors_for_one_seat_freeze_it_and_neither_branch_wins"),
    ("a note opens for a key it does not name", "src/derivation.rs", "if Some(self.holder) != effect.exercise().key()", "if false && Some(self.holder) != effect.exercise().key()",
     "a_thief_with_an_agents_key_gets_what_the_note_says_and_only_until_it_ends"),
    ("a stolen note outlives its withdrawal", "src/derivation.rs", "Some(FactState::Refused(r)) => refused = Some(r.clone()),", "Some(FactState::Refused(_)) => (),",
     "a_thief_with_an_agents_key_gets_what_the_note_says_and_only_until_it_ends"),
]
# The generated books: one fault for each term a passed-on note must keep within the note above.
generated = "books_nobody_wrote_get_the_models_answers"
stories += [
    ("a passed-on note names another thing", "src/profile.rs", "            && self.coverage.covers(&child.coverage)\n", "", generated),
    ("a passed-on note names another operation", "src/profile.rs", "            && child.operations.is_subset(&self.operations)\n", "", generated),
    ("a passed-on note has a wider window", "src/profile.rs", "            && self.interval.covers(child.interval)\n", "", generated),
    ("a passed-on note keeps every onward pass", "src/profile.rs", "child.redelegations < self.redelegations", "child.redelegations <= self.redelegations", generated),
]
cases += [(f"story: {label}", name, needle, replacement, "scenarios", test) for label, name, needle, replacement, test in stories]

# A group's raw record read as svrngs's door read it (group/record.rs; ported from svrngs door/house.rs), held to the
# record reader's own vectors (tests/conformance/record.json).
record = "community/src/group/record.rs"
read_back = "a_groups_record_reads_as_svrngs_read_it"
moved = [
    ("a founder's say begins with the house, not when they began", 'let span = (s.joined.unwrap_or(FOUNDED_AT), s.left);', 'let span = (s.joined.unwrap_or(0), s.left);'),
    ('a leaver keeps their say', '        acts.extend(left);\n', '        drop(left);\n'),
    ("an entry for a name two people had counted as the first's", '(one, None) => Ok(one),', '(one, _) => Ok(one),'),
    ('an entry dated before the house counted', 'if e.ts_unix <= FOUNDED_AT {', 'if false && e.ts_unix <= FOUNDED_AT {'),
    ("refs this build can't read read as keyed", 'Some(_) => return Err(Some(Uncounted::Unreadable)),', 'Some(_) => Refs::Keyed,'),
    ('an act speaking as someone else counted', 'if (act.get("actor"))', 'if false && (act.get("actor"))'),
    ("a grant of the house's say counted", 'if scope == room => {', 'if false && scope == room => {'),
    ('an undoing of membership counted', 'if targets.iter().any(|t| ours.contains(t)) => {', 'if false && targets.iter().any(|t| ours.contains(t)) => {'),
    ("a position's older `about` not read", '("position", &["about", "citing"]),', '("position", &["citing"]),'),
    ('an unsure entry read as its first reading', 'Some(acts) => Made::Unsure(acts, read, could),', 'Some(acts) => Made::Line(Box::new(acts[0].clone()), read),'),
    ("a correction not its writer's undoing", 'let Some(by) = by.map(human).filter(|_| !targets.is_empty()) else {', 'let Some(by) = by.map(human).filter(|_| false) else {'),
    ('the simplest fork not told as its two readings', 'let simple = forks == 1', 'let simple = false && forks == 1'),
    ('a forked act never absent', 'unsure.push([r, vec![gone]].concat());', 'unsure.push([r.clone(), vec![gone, r[0].clone()]].concat()[..1].to_vec());'),
    ("an entry not following its writer's last not a gap", 'RecordGap::SequenceHole { actor, .. } | RecordGap::WrongPrevious { actor, .. } => {', 'RecordGap::SequenceHole { actor, .. } => {'),
    ('a fork not said as whose', '(None, Some(name)) => Whose::Forked(name),', '(None, Some(_)) => Whose::Nobody,'),
    ("a carrier's `<part>/act` not read", 'k == "act" || k.ends_with("/act")', 'k == "act"'),
    ("a page's own `act` not read", 'k == "act" || k.ends_with("/act")', 'k.ends_with("/act")'),
    ("another app's entry read as House rules'", 'p.get("app").and_then(Value::as_str) == Some(app)', 'p.get("app").is_some() || app.is_empty()'),
    ('an entry for a name counted for one who joined after it', '        .filter(joined)\n', '        .filter(|s| joined(s) || true)\n'),
    ("a keyed entry's references read as older ids", 'let fields = if e.refs == Refs::Named { refs(op) } else { &[] };', 'let fields = refs(op);'),
    ('an undoing of an earlier act from a fork dropped', 'undoes.extend(u.into_iter().filter(earlier));', 'undoes.extend(u.into_iter().filter(earlier).filter(|_| false));'),
    ('a reference read again once all is read widened to its id as written', 'if each.is_empty() {', 'if each.is_empty() || self.made[i].is_some() {'),
]
cases += [(f"record: {label}", record, needle, replacement, "group", read_back) for label, needle, replacement in moved]

# The lean group engine (community/src/group/): each law and the fault that breaks it, caught by the vectors frozen from
# the comparison with the old judgment (group.json), the engine's own stories (group) or Core RBAC (group_rbac).
fold = "community/src/group/fold.rs"
check = "community/src/group/check.rs"
# The one walk the door and a page's check share (community/src/group/walk.rs).
walk = "community/src/group/walk.rs"
settings = "community/src/group/settings.rs"
dual = "every_group_vector_answers_as_frozen"
cases += [(f"group: {label}", name, needle, replacement, suite, test) for label, name, needle, replacement, suite, test in [
    ("canon asked to count from the second after a proposal was put", fold, "canon_institution::asked(act, scope, filed)", "canon_institution::asked(act, scope, filed + 1)", "group", dual),
    ("an answer in its proposal's second shown as none", fold, "    said >= filed\n", "    said > filed\n", "group", "a_yes_dated_before_its_proposal_is_no_answer_and_one_in_its_second_is"),
    ("an answer dated before its proposal shown as counted", fold, "    said >= filed\n", "    true\n", "group", "a_yes_dated_before_its_proposal_is_no_answer_and_one_in_its_second_is"),
    ("a proposal filed before its scope had a procedure counts", fold, ".filter(|r| r.since < t && !self.lapsed(r, t))", ".filter(|r| !self.lapsed(r, t))", "group", "a_proposal_filed_before_its_scope_has_a_procedure_never_counts"),
    ("one submission counted twice", fold, "&& decider.open(&puts, &fates, j, filed)", "&& false", "group", "one_submission_counts_once_and_an_identical_one_after_it_is_resolved_counts_afresh"),
    ("a writer's own waiting proposal withdrawn only by agreement", fold, "            fates[i].agreed = Some(filed);\n            continue;\n", "", "group", dual),
    ("a settled proposal reopened by what is written after", fold, "for t in times.into_iter().filter(|t| filed <= *t && *t <= until) {", "for t in [until] {", "group_sweep", "the_door_answers_every_generated_history_as_the_plain_model_does"),
    ("an agreed removal ends nothing", fold, "Some(t) => find(t).map(|t| (t, Why::Withdrawn)).into_iter().collect(),", "Some(_) => Vec::new(),", "group", "two_holders_one_seated_again_while_a_use_is_in_flight"),
    ("a replacement leaves what it replaces in force", fold, ".map(|o| (o, Why::Superseded))", ".map(|o| (o, Why::Superseded)).filter(|_| false)", "group", "a_unit_other_than_the_one_agreed_is_unreadable_never_converted"),
    ("an acceptance from before the seat was agreed counts", fold, "a.actor == actor && since <= a.ts_unix && a.ts_unix <= at", "a.actor == actor && a.ts_unix <= at", "group", "acceptance_starts_a_seat_only_where_the_job_says_so"),
    ("a writer's lost newest entry never a gap", fold, ".filter(|(_, (_, id))| !ids.contains(id))", ".filter(|(_, (_, id))| false && !ids.contains(id))", "group", "complete_hole_complete_and_a_rollback_remembered_across_a_restart"),
    ("a hole once rules are written holds nothing", fold, "let holds = !read.slice.complete && (caution == Caution::Strict || wrote);", "let holds = false && wrote;", "group", "a_hole_holds_once_the_group_has_written_rules_or_always_under_strict"),
    ("the evidence leaves out the gaps", fold, 'hash.update(serde_json::to_vec(gaps).expect("gaps serialize"));', 'hash.update(b"[]");', "group", "complete_hole_complete_and_a_rollback_remembered_across_a_restart"),
    ("the evidence reads each entry's id, not what it says", fold, 'let bytes = serde_json::to_vec(e).expect("an entry serializes");', 'let bytes = serde_json::to_vec(&e.id).expect("an entry serializes");', "group", "evidence_covers_each_entry_s_content_not_only_its_id"),
    ("an entry hashed by its id alone, against the record's own JSON", fold, 'let bytes = serde_json::to_vec(e).expect("an entry serializes");', 'let bytes = serde_json::to_vec(&e.id).expect("an entry serializes");', "group", "the_evidence_is_the_record_and_what_was_learned_as_one_json"),
    ("a line by an actor a gap names read on", fold, " && !named.contains(&e.actor)", "", "group", "a_record_read_on_from_its_fold_answers_as_the_whole_folded_anew"),
    ("a correction read on", fold, " && e.corrects.is_none()", "", "group", "a_record_read_on_from_its_fold_answers_as_the_whole_folded_anew"),
    ("a proposal withdrawn while it waited carries at its deadline", fold, "                && *ended < agreed\n", "                && false && *ended < agreed\n", "group", "a_proposal_withdrawn_while_it_waits_never_carries"),
    ("a rule's line read on", fold, "!super::rules(e, app) && ", "", "group", "a_record_read_on_from_its_fold_answers_as_the_whole_folded_anew"),
    ("the evidence not read on", fold, "    folded.state.evidence = folded.seen.close(&record.spans, &folded.gaps, &folded.next);\n", "", "group", "a_record_read_on_from_its_fold_answers_as_the_whole_folded_anew"),
    ("the newest entries not read on", fold, "    folded.next.went_on(again.iter());\n", "", "group", "a_record_read_on_from_its_fold_answers_as_the_whole_folded_anew"),
    ("read on from the end, not where the record differs", fold, "    if !folded.seen.back_to(from) {\n        return None;\n    }\n", "", "group", "a_record_read_on_from_its_fold_answers_as_the_whole_folded_anew"),
    ("read on past an entry never read", fold, "let after = folded.whole && from <= folded.seen.entries;", "let after = folded.whole;", "group", "a_record_read_on_from_its_fold_answers_as_the_whole_folded_anew"),
    ("read on from a record a fork's line was put back in", fold, "let after = folded.whole && from", "let after = from", "group", "a_fork_seen_is_never_resolved_by_a_copy_that_drops_one_branch"),
    ("forks not remembered", fold, "    next.forked(&entries, &gaps);\n", "", "group", "a_fork_seen_is_never_resolved_by_a_copy_that_drops_one_branch"),
    ("a fork's line gone not read as seen", fold, "let back = next.restored(&entries);", "let back: Vec<Entry> = Vec::new();", "group", "a_fork_seen_is_never_resolved_by_a_copy_that_drops_one_branch"),
    ("a fork seen not told again", fold, "                gaps.push(RecordGap::SequenceFork {", "                drop(RecordGap::SequenceFork {", "group", "a_fork_seen_is_never_resolved_by_a_copy_that_drops_one_branch"),
    ("a room's term end never read again", fold, ".chain(terms)", ".chain(terms.filter(|_| false))", "group", "a_room_given_for_a_term_is_read_again_the_second_it_ends"),
    ("a term read again a second late", fold, "h.checked_add(1)", "h.checked_add(2)", "group", "a_room_given_for_a_term_is_read_again_the_second_it_ends"),
    ("a place's end in the house never read again", fold, "ActKind::Grant { horizon, .. } => horizon", "ActKind::Grant { horizon, .. } if !members.contains(a) => horizon", "group", "a_seat_is_read_again_the_second_its_members_place_ends"),
    ("a room's grant done waiting never read again", fold, ".chain(waits)", ".chain(waits.filter(|_| false))", "group", "a_room_asked_under_a_wait_is_read_again_when_the_wait_ends"),
    ("a proposal's wait never read again", fold, "                deadlines.extend(out.deadline);", "                let _ = &out.deadline;", "group", "a_record_read_on_from_its_fold_answers_as_the_whole_folded_anew"),
    ("a change of procedure's wait never read again", fold, "            deadlines.extend(out.deadline);\n        }\n        proposals.push(out);\n    }\n    let procedures", "            let _ = &out.deadline;\n        }\n        proposals.push(out);\n    }\n    let procedures", "group", "a_change_of_procedure_under_a_wait_is_read_again_when_the_wait_ends"),
    ("read on past a recheck", fold, "let fresh = state.at <= at && state.recheck.is_none_or(|r| at < r);", "let fresh = state.at <= at;", "group", "a_record_read_on_from_its_fold_answers_as_the_whole_folded_anew"),
    ("the active set judged by its first job only", walk, "for a in r.jobs {", "for a in r.jobs.iter().take(1) {", "group", "the_active_set_is_judged_whole_before_any_grant"),
    ("another member's seat holds the job", walk, ".filter(|(_, m)| *m == k)", ".filter(|_| true)", "group_rbac", "check_is_core_rbac_on_every_small_state_up_to_renaming"),
    ("a together never required", walk, ".filter(|x| x.jobs.contains(&j.name))", ".filter(|x| false && x.jobs.contains(&j.name))", "group", dual),
    ("holding enough where the job says each change names it", walk, "let implied = j.takes == super::Takes::Held && held.len() == 1;", "let implied = held.len() == 1;", "group_rbac", "check_is_core_rbac_on_every_small_state_up_to_renaming"),
    ("a most in another unit read as this one", walk, "            Some(q) if q.unit == m.unit && q.value <= m.value => {\n                j.most", "            Some(q) if q.value <= m.value => {\n                j.most", "group", "a_unit_other_than_the_one_agreed_is_unreadable_never_converted"),
    ("the group's most read above the owner's", walk, "let m = owner.into_iter().chain(group).min()?;", "let m = group.or(owner)?;", "group", dual),
    ("a guest let in where the group shuts guests out", walk, "if l.no_guests && r.comes == Comes::Guest {", "if false && l.no_guests && r.comes == Comes::Guest {", "group", dual),
    ("what can't be known answered anyway", walk, "Given::Whole => !u.commands && sets(u.thing.as_ref(), thing),", "Given::Whole => false,", "group", dual),
    ("readings that differ answered as the first", check, "        Some(_) => Decision::Unknown {\n            reason: Reason::Unsure,\n        },", "        Some(d) => d.clone(),", "group", dual),
    ("a pin to a seat no longer held stands", walk, ".ok_or(Reason::StaleActivation),", ".or_else(|| held.first().map(|s| alloc::vec![seated(s)])).ok_or(Reason::StaleActivation),", "group", dual),
    ("a seat from a replaced revision joins the new one", walk, "    if mixed {", "    if false && mixed {", "group", dual),
    ("an unreadable setting in force ignored", walk, "if h.value.is_none() && sets(h.thing.as_ref(), thing)", "if false && h.value.is_none() && sets(h.thing.as_ref(), thing)", "group", dual),
    ("the JSON a page calls checks a use without its jobs", "community/src/group.rs", "Call::Check { state, offer, use_ } => serde_json::json!(check(&state, &offer, &use_)),", "Call::Check { state, offer, use_ } => serde_json::json!(check(&state, &offer, &Use { jobs: Vec::new(), ..use_ })),", "group", dual),
    ("a job written without takes is held enough", settings, "    /// Holding it by one seat is enough; naming it still works.\n    Held,\n    /// Each request names it.\n    #[default]\n    Named,", "    /// Holding it by one seat is enough; naming it still works.\n    #[default]\n    Held,\n    /// Each request names it.\n    Named,", "group", "a_job_written_without_takes_is_named_with_each_request"),
    ("those still waited on read from every answer ever written", fold, ".filter(|a| counts.contains(&a.id) && answers_at(a.ts_unix, filed))", ".filter(|a| true || counts.contains(&a.id) && answers_at(a.ts_unix, filed))", "group", "a_yes_taken_back_leaves_its_writer_waited_on_and_either_fresh_yes_carries_it"),
    ("a yes taken back still counted", fold, "        .filter(|a| !took.contains_key(a.id.as_str()))\n", "        .filter(|a| !took.contains_key(a.id.as_str()))\n        .filter(|a| !matches!(a.kind, ActKind::Revert { .. }))\n", "group", "a_yes_corrected_before_agreement_is_removed_and_after_it_reverses_nothing"),
    ("a proposal's own record left without the undoings of its answers", fold, "            .chain(undoings)\n", "            .chain(Vec::<&Act>::new())\n", "group", "a_yes_taken_back_leaves_its_writer_waited_on_and_either_fresh_yes_carries_it"),
    ("whose computer wrote a proposal not said", fold, "p.via = via.get(&p.act).cloned();", "p.via = None;", "group", "the_state_holds_every_proposal_and_answer_the_page_shows"),
    ("a rule in prose said without whom it waits on", fold, "decider.pending(&mut out, (a, scope, a.ts_unix), rule, &electorate, &answers);", "let _ = (rule, &electorate);", "group", "the_state_holds_every_proposal_and_answer_the_page_shows"),
    ("a change of how the group decides left out", fold, "                rule: adopted,\n                scope,\n                ..\n            } => {", "                rule: adopted,\n                scope,\n                ..\n            } if false => {", "group", "the_state_holds_every_proposal_and_answer_the_page_shows"),
    ("an answer said without its reason", fold, "because: s.position.because.clone(),", "because: String::new(),", "group", "the_state_holds_every_proposal_and_answer_the_page_shows"),
    ("answers the readings tell apart make a proposal unsure", fold, "let bare = |p: &Proposal| Proposal {\n            answers: Vec::new(),\n            ..p.clone()\n        };", "let bare = |p: &Proposal| p.clone();", "group", "an_answer_the_readings_tell_apart_leaves_a_proposal_as_all_of_them_hold_it"),
    ("an answer one reading alone holds said", fold, ".filter(every)", ".filter(|_| true)", "group", "an_answer_the_readings_tell_apart_leaves_a_proposal_as_all_of_them_hold_it"),
    ("an unsure proposal said without the answers every reading holds", fold, "                replaced_by: None,\n                answers,\n", "                replaced_by: None,\n                answers: Vec::new(),\n", "group", "the_state_holds_every_proposal_and_answer_the_page_shows"),
    ("one person's revert undoes a procedure", fold, "_ if undoes_procedure(a) => Aside::UndoesProcedure,", "_ if false && undoes_procedure(a) => Aside::UndoesProcedure,", "group", "a_procedure_is_never_undone_by_one_persons_revert_or_supersession"),
    ("a value spelled otherwise read as the value", settings, "if read.as_ref().is_ok_and(|s| s.text() != text) {", "if false && read.as_ref().is_ok_and(|s| s.text() != text) {", "group_spelling", "any_other_spelling_of_a_value_reads_as_words"),
    ("a command placed in two rooms at once counted in one", fold, "(rooms.len() == 1)", "(!rooms.is_empty())", "access", "no_command_without_a_unique_initial_room"),
    ("a command put forward by someone other than its lender", fold, "first_room(&held, a).map(Scope::as_str) != Some(super::COMMANDS) || !theirs", "first_room(&held, a).map(Scope::as_str) != Some(super::COMMANDS) || (false && !theirs)", "group_commands", "every_reader_case_answers_alike"),
    ("a command counted outside its room", fold, "first_room(&held, a).map(Scope::as_str) != Some(super::COMMANDS) || !theirs", "(false && first_room(&held, a).map(Scope::as_str) != Some(super::COMMANDS)) || !theirs", "group_commands", "every_reader_case_answers_alike"),
    ("a command's people kept in the order written", settings, "pub people: BTreeSet<String>,", "pub people: Vec<String>,", "group_spelling", "any_other_spelling_of_a_value_reads_as_words"),
    ("a command spelled otherwise approves", settings, "(approval.command.text() == text).then_some(approval.command)", "Some(approval.command)", "group_commands", "an_approval_is_its_one_spelling_and_names_are_words"),
    ("an entry tied to no one key decides as whom it names", "community/src/group/record.rs", "Made::Line(a, _) if !kept[i].tied => {", "Made::Line(a, _) if false && !kept[i].tied => {", "group_commands", "every_reader_case_answers_alike"),
    ("an entry tied to no one key decides by being set aside", "community/src/group/record.rs", "Some(one) => Ok((one, false)),", "Some(_) => Err(Uncounted::NoKey),", "group_commands", "every_reader_case_answers_alike"),
    ("a leave and a rejoin in one second ordered by how keys sort", "community/src/group/record.rs", "Some((_, last)) if last.is_none_or(|l| from <= l) => {", "Some((_, last)) if last.is_none_or(|l| from < l) => {", "group_commands", "every_reader_case_answers_alike_with_keys_as_long_as_real_ones"),
    ("one person who joined again read as two of that name", "community/src/group/record.rs", "let keys: BTreeSet<&str> = spans", "let keys: Vec<&str> = spans", "group_sweep", "the_door_answers_every_generated_history_as_the_plain_model_does"),
    ("an unreadable act of the rules leaves the approvals read", fold, "        } => entry(&r.id).is_some_and(act),", "        } => false && entry(&r.id).is_some_and(act),", "group_commands", "every_reader_case_answers_alike"),
    ("a yes dated before a change of procedure counts", fold, "canon_institution::asked(act, scope, filed)", "canon_institution::asked(act, scope, i64::MIN)", "group", "a_change_of_procedure_is_decided_once_from_when_it_was_put"),
    ("a command's wait counted from its writing, not its placing", fold, "}) => (held.iter().filter(placing).map(|p| p.ts_unix)).fold(a.ts_unix, i64::max),", "}) => (held.iter().filter(placing).map(|p| p.ts_unix)).fold(a.ts_unix, i64::min),", "group", "a_command_waits_from_when_it_is_put_to_the_room"),
    ("someone not in the group puts a proposal", fold, "                _ if !holds(p.act, scope, t) => Some(NoEffect::NotHolder),", "                _ if !holds(p.act, scope, t) => None,", "group", "only_who_belongs_puts_a_proposal"),
    ("members lists met by union", settings, "Some(had) => had.intersection(m).cloned().collect(),", "Some(had) => had.union(m).cloned().collect(),", "group", "member_lists_in_force_meet_as_the_people_every_one_names"),
]]

# The proof's sweep (community/tests/group_sweep.rs): the door's one path against a plain model of what the group agreed,
# over generated histories composed with a lender's offer, delivered in two orders. Each fault the proof names.
door = "community/src/group/door.rs"
record = "community/src/group/record.rs"
swept = "the_door_answers_every_generated_history_as_the_plain_model_does"
cases += [(f"group: {label}", name, needle, replacement, "group_sweep", swept) for label, name, needle, replacement in [
    ("a group widens an offer: its range stands where the offer's most is dropped", door, "Some(Declared::Amount { most, .. })) => (k::FactState::Established, *most),", "Some(Declared::Amount { .. })) => (k::FactState::Established, None),"),
    ("an absent decision counts as yes", door, "Some(Answer::Unknown { .. }) | None => (k::FactState::Missing, None),", "Some(Answer::Unknown { .. }) | None => (k::FactState::Established, None),"),
    ("an agent's position tallied as a voter of its own", record, "        return Ok((k, true));", "        return Ok((&e.actor, true));"),
    ("a withdrawal is forgotten", fold, "Some(t) => find(t).map(|t| (t, Why::Withdrawn)).into_iter().collect(),", "Some(_) => Vec::new(),"),
    ("a procedure approves itself", fold, "let under = d.deciding(scope.as_ref(), a.ts_unix);", "let under = rule.clone();"),
    ("a back-dated filing cuts a notice period", fold, "}) => (held.iter().filter(placing).map(|p| p.ts_unix)).fold(a.ts_unix, i64::max),", "}) => (held.iter().filter(placing).map(|p| p.ts_unix)).fold(a.ts_unix, i64::min),"),
    ("two encodings of one choice", settings, "(approval.command.text() == text).then_some(approval.command)", "Some(approval.command)"),
    ("two orders of one choice of people", settings, "pub people: BTreeSet<String>,", "pub people: Vec<String>,"),
    ("an unattributable entry decides", record, "Made::Line(a, _) if !kept[i].tied => {", "Made::Line(a, _) if false && !kept[i].tied => {"),
    ("a rule's author lifts it alone", fold, "            && decider.open(&puts, &fates, t, filed)\n", ""),
    ("the group left out of the Required set", door, "for group in lend.requires.iter().chain(&lend.narrows) {", "for group in states.keys() {"),
    ("arrival order changes a verdict", fold, "        put.sort_by(|x, y| (x.ts_unix, &x.id).cmp(&(y.ts_unix, &y.id)));\n", ""),
    ("the lender's stated count of people at once ignored", door, "if let Some(n) = lend.offer.at_once {", "if let Some(n) = lend.offer.at_once.filter(|_| false) {"),
    ("the lender's unstated count of people at once read as none", door, "if let Some(n) = sent.using.everyone {", "if let n = sent.using.everyone.unwrap_or(0) {"),
    ("a group's stated count of its people at once ignored", walk, "Some(&k) if k > u32::from(n.get()) => {", "Some(&k) if false && k > u32::from(n.get()) => {"),
    ("a group's unstated count of its people at once read as none", walk, "match using.ours.get(c.group) {", "match using.ours.get(c.group).or(Some(&0)) {"),
    ("a guest let in where the lender welcomes none", walk, "if r.comes == Comes::Guest && !offer.guests {", "if false {"),
    ("a guest let in where the group agreed none", walk, "if l.no_guests && r.comes == Comes::Guest {", "if false && l.no_guests && r.comes == Comes::Guest {"),
    ("a change of procedure put by someone not in the group", fold, "if !holds(a, scope.as_ref(), a.ts_unix) {", "if false && !holds(a, scope.as_ref(), a.ts_unix) {"),
]]
occupancy = "people_at_once_and_guests_are_judged_from_the_counts_stated"
cases += [("group: by hand, a group's unstated count read as none", walk, "match using.ours.get(c.group) {", "match using.ours.get(c.group).or(Some(&0)) {", "group_sweep", occupancy)]
cases += [("group: by hand, a guest let in where the group agreed none", walk, "if l.no_guests && r.comes == Comes::Guest {", "if false && l.no_guests && r.comes == Comes::Guest {", "group_sweep", occupancy)]
# Replay (community/src/group/replay.rs): a kept decision gives its verdict from the bytes it pins and from nothing else.
replay = "community/src/group/replay.rs"
replayed = "a_kept_decision_replays_from_the_bytes_it_pins_and_from_nothing_else"
cases += [(f"group: {label}", name, needle, replacement, "group_sweep", replayed) for label, name, needle, replacement in [
    ("replay reads a record other than the head read", replay, "if pin(given) != r.sha256 {", "if false && pin(given) != r.sha256 {"),
    ("an offer's bytes unpinned", door, "&Sha256::digest(&offer)", "&Sha256::digest(b\"offer\")"),
    ("a kept command other than the one judged replays", replay, "if d.effect.fingerprint() != kept.decision.exercise_fingerprint {", "if false && d.effect.fingerprint() != kept.decision.exercise_fingerprint {"),
    ("a refusal replayed as permit", replay, "let replayed = (kept.decision)\n        .replay(&d.basis, &k::Evidence::default())\n        .map_err(Unreplayed::Kernel)?;", "let replayed = kept.decision.clone();"),
]]
# What binds (walk.rs Given): a group decides its door and turns, and what the lend gives it or its owner said yes to;
# the walk composes exactly that and says the rest.
cases += [(f"group: {label}", name, needle, replacement, "group_sweep", swept) for label, name, needle, replacement in [
    ("a limit part the lend leaves with its owner applied", walk, "_ if acts.contains(act) || has(kinds) =>", "_ if true =>"),
    ("a limit the lend gives by its act dropped", walk, "_ if acts.contains(act) || has(kinds) =>", "_ if has(kinds) =>"),
    ("a lend giving nothing more read as giving every kind", walk, "[Kind::NoGuests, Kind::Most].into()", "[Kind::NoGuests, Kind::Most, Kind::Members, Kind::AtOnce].into()"),
    ("a limit part passed but not bound left unsaid", walk,
     "                    None => out.insert(Unbound {\n                        group,\n                        act,\n                        part,\n                        why,\n                    }),",
     "                    None => {\n                        let _ = why;\n                        false\n                    }"),
]]
# Every setting in force on the thing is bound or said: a job, its seats and togethers where the lend leaves who may
# ask with its owner.
said = "every_setting_in_force_is_bound_or_said"
job_said = "vec![(Part::Job, given.jobs_because(&h.act, required), why)]"
cases += [(f"group: {label}", walk, needle, replacement, "group_sweep", said) for label, needle, replacement in [
    ("a job in force dropped from the report", job_said, "vec![]"),
    ("a job the lend leaves with its owner taken as bound, unenforced", job_said, "vec![(Part::Job, Some(Because::Given), why)]"),
    ("a seat said on every thing, not its job's", "Some(Value::Seat(s)) => job(&s.job),", "Some(Value::Seat(_)) => None,"),
]]
cases += [(f"group: {label}", name, needle, replacement, "group_sweep", test) for label, name, needle, replacement, test in [
    ("a refusal names a part that didn't refuse", walk, "setting(act, Part::Members),", "setting(act, Part::NoGuests),", swept),
    ("a refusal says only what one reading kept it out by", walk, "        Answer::No { .. } => {", "        Answer::No { .. } if false => {", swept),
    ("a kept reason replayed unchecked", replay, "if let Some(group) = otherwise {", "if let Some(group) = otherwise.filter(|_| false) {", replayed),
]]
chosen = "a_groups_door_and_turns_bind_always_and_a_shrink_only_on_the_lenders_yes"
cases += [(f"group: delegation: {label}", walk, needle, replacement, "group_sweep", chosen) for label, needle, replacement in [
    ("a group shrinks a member's offer without their yes", "        if comes == Comes::Guest {\n", "        if true {\n"),
    ("the lender's yes ignored", "let yes = owners_yes(facts, &lend.lender).collect();",
     "let yes = owners_yes(facts, &lend.lender).filter(|_| false).collect();"),
    ("a door setting dropped for guests", "[Kind::NoGuests, Kind::Most].into()", "[Kind::Most].into()"),
    ("a turn held back without the lender's yes", "[Kind::NoGuests, Kind::Most].into()", "[Kind::NoGuests].into()"),
    ("someone else's assent counted as the lender's", ".filter(move |(_, d)| d.yes.contains(owner))",
     ".filter(move |(_, d)| !d.yes.is_empty())"),
]]
# One decider for each entry: what the state says an entry came to is the fold's own accounting, so one said counted
# reached canon's fold, and a setting outside the house is said to bind nothing, never dropped.
cases += [(f"group: {label}", name, needle, replacement, "group_sweep", swept) for label, name, needle, replacement in [
    ("an act canon doesn't verify said counted", fold, "    took.extend(\n        unverified\n", "    took.extend(\n        Vec::<ActId>::new()\n"),
    ("each entry said as the record reader read it, not as folded", fold, "state.entries = taken(&read.entries, &readings);", "state.entries = read.entries.clone();"),
    ("a setting outside the house read as one by someone not holding it", fold, "Some(NoEffect::OutsideHouse)\n", "Some(NoEffect::NotHolder)\n"),
    ("a setting outside the house on the thing left unsaid", walk, "vec![(Part::OutsideHouse, None, Unenforced::OutsideHouse)]", "vec![]"),
]]
# Each person counts once, by their latest word, as canon counts: the model's proposer is a yes only until their own
# later word, by hand and in the sweep, whose generator makes people speak twice.
model = "community/tests/sweep/model.rs"
held_yes = ("(says.get(w).copied()).or_else(|| (*w == p.by).then_some(Say::Yes))",
            "((*w == p.by).then_some(Say::Yes)).or_else(|| says.get(w).copied())")
cases += [(f"group: the model holds a proposer a yes whatever they say after ({how})", model, *held_yes, "group_sweep", test)
          for how, test in [("by hand", "each_person_counts_once_by_their_latest_word"), ("swept", swept)]]
# Whose yes could carry what waits: anyone whose latest word isn't yes, so who said no, the proposer after their own.
turned = "whose_yes_could_carry_it_names_who_said_no_and_their_turn_carries_it"
cases += [(f"group: {label}", fold, "Some(pull) => *pull != canon_core::Pull::Toward,", replacement, "group", turned)
          for label, replacement in [
    ("whose yes could carry it leaves out who said no", "Some(_) => false,"),
    ("whose yes could carry it leaves out the proposer after their own no",
     "Some(pull) => *pull != canon_core::Pull::Toward && Some(**a) != writer,"),
]]
# Who a waiting proposal waits on, and whose yes could carry it, are of the vote canon counts now: under a rule that
# asks twice, the second counts only answers after its opening, from the house then, the proposer's act no yes there.
second = "a_second_vote_waits_on_those_yet_to_answer_it_not_on_who_answered_the_first"
cases += [(f"group: {label}", fold, needle, replacement, "group", test) for label, needle, replacement, test in [
    ("a second vote counts answers from before it opened", ".filter(|a| first || a.ts_unix > since)", ".filter(|_| true)", second),
    ("a proposal its writer's yes in a second vote", "let writer = first.then_some(p.actor.as_str());",
     "let writer = Some(p.actor.as_str());", second),
    ("a second vote waits on people before it opens", "Some(since) if since <= self.at => Vote::Open {",
     "Some(since) => Vote::Open {", second),
    ("a second vote put to the house of the first", "second = canon.holders_at(asked.1, since);",
     "second = canon.holders_at(asked.1, asked.2);", "a_second_vote_after_turnover_asks_the_house_it_opened_to"),
]]
cases += [("group: an approval covers only the verb the code knows", walk, "&& r.op == Some(c.verb.as_str())", "&& r.op == Some(c.verb.as_str()) && c.verb == \"set\"", "group_sweep", "an_operation_and_unit_no_code_names_are_approved_and_narrowed")]
# A setting's room is its words' and its author's placement in the same second, alike (canon's `scoped`).
placement = "a_settings_room_is_its_words_and_its_authors_placement_alike"
cases += [(f"group: {label}", fold, needle, replacement, "group_sweep", placement) for label, needle, replacement in [
    ("a setting placed in another room than its words name read by its words",
     "        if at.is_empty() || agrees(x) {", "        if true || at.is_empty() || agrees(x) {"),
    ("one placed setting sets aside others' unplaced ones",
     "        if at.is_empty() || agrees(x) {",
     "        if (at.is_empty() && (p.scope.is_none() || !placed.iter().any(|y| agrees(y) && y.0.filed <= p.filed))) || agrees(x) {"),
    ("a placement written later moves a setting",
     ".filter(|s| s.ts_unix == a.ts_unix && s.actor == a.actor)", ".filter(|s| s.actor == a.actor)"),
]]
# A room inside the house is given and taken back by the procedures of the rooms covering it, as canon-institution
# reads each grant and withdrawal (fold.rs `Rooms`), and a room taken back is decided by the room covering it.
cases += [(f"group: {label}", fold, needle, replacement, "rooms", test) for label, needle, replacement, test in [
    ("a room given by one member holding the house", "Some(v) => v.holders_at(scope, t),", "Some(_) => canon.holders_at(scope, t),",
     "a_room_is_given_by_the_houses_procedure_never_by_one_member"),
    ("a room with no procedure of its own given by one member", "Some(v) => v.holders_at(scope, t),",
     "Some(_) => canon.holders_at(scope, t),", "a_room_with_no_procedure_of_its_own_is_given_and_taken_back_by_the_houses"),
    ("who holds a room read without the procedure above it", ".filter(|r| !decider.lapsed(r, at.saturating_add(1)))",
     ".filter(|r| r.scope.is_some() && !decider.lapsed(r, at.saturating_add(1)))",
     "a_room_is_taken_back_by_the_houses_procedure_never_by_one_member"),
    ("a room taken back keeps the procedure its holders had", "back.is_some_and(|m| r.since <= m)",
     "false && back.is_some_and(|m| r.since <= m)", "a_room_taken_back_is_decided_by_the_room_covering_it"),
]]
# Mild first (community/tests/sanctions.rs): a sanction is held to the ladder its group adopted, counted by canon's
# ladder on the member and the rule's every wording, of what was in force when its breach happened, since their last
# repair then; it lapses at its own end and the door and the rules page give one answer on it.
story = "dana_leaves_the_printer_hot"
cases += [(f"group: sanctions: {label}", name, needle, replacement, "sanctions", test) for label, name, needle, replacement, test in [
    ("a sanction harder than its rung comes into force", fold, "if !rung.is_some_and(|r| r.allows(&s.step, since))",
     "if false && !rung.is_some_and(|r| r.allows(&s.step, since))", story),
    ("a rung bounds no length", settings, "!step.until().is_some_and(long)", "true", story),
    ("a sanction never lapses", fold, "let lapsed = live && until.is_some_and(|u| u <= at);",
     "let lapsed = false && until.is_some_and(|u| u <= at);", story),
    ("a sanction's end never read again", fold, "deadlines.extend(until.filter(|u| live && *u > at));", "let _ = live;", story),
    ("a repair resets no count", fold, "canon_core::ladder(prior.iter().map(|(_, c)| c), keyed, true)",
     "canon_core::ladder(prior.iter().map(|(_, c)| c), keyed, false)", story),
    ("a second decision on one breach climbs a rung", fold, "in_force(puts, fates, j, s.breach)",
     "in_force(puts, fates, j, since)", "a_second_decision_on_one_breach_is_no_harsher_than_the_first"),
    ("a repair agreed after the breach resets its count", fold, "in_force(puts, fates, j, s.breach)",
     "in_force(puts, fates, j, if matches!(value(j), Some(Value::Repair(_))) { since } else { s.breach })",
     "a_repair_before_the_breach_resets_and_one_after_it_does_not"),
    ("a sanction for a breach after it decided", fold, "_ if later(p) => Some(NoEffect::BreachLater),",
     "_ if false && later(p) => Some(NoEffect::BreachLater),", "a_sanction_for_a_breach_after_it_is_words"),
    ("a held sanction names nothing it counted", fold, "counted: counted.iter().map(|c| c.act.to_string()).collect(),",
     "counted: Vec::new(),", story),
    ("a reworded rule starts a new ladder", fold, "while let Some(id) = ids.get(i).cloned() {",
     "while let Some(id) = None::<ActId> {", "a_reworded_rule_keeps_its_ladder"),
    ("a sanction on a guest key decided", fold, "_ if stranger(p) => Some(NoEffect::NotMember),",
     "_ if false && stranger(p) => Some(NoEffect::NotMember),", "a_sanction_on_a_guest_key_is_words"),
    ("no ladder read as any", fold, "fates[i].held = Some(Why::NoLadder);", "",
     "with_no_ladder_a_sanction_is_said_never_enforced"),
    ("a pause lets in whom it keeps out, at the door and on the page", walk,
     "            Step::Pause { .. } => {\n                let f = finding(Stage::Sanctioned, refused, refuse(Reason::Sanctioned));\n                j.findings.push(f);\n            }",
     "            Step::Pause { .. } => {}", story),
    ("an amount over a lower most let in", walk, "                    Some(q) if q.unit == m.unit && q.value <= m.value => {\n                        j.most",
     "                    Some(_) => {\n                        j.most", "a_lower_most_refuses_over_it_and_binds_only_where_the_layer_says"),
    ("a sanction binds where the lend gives none and its owner said no yes", walk, "&& c.given.binds(&h.act, Some(Kind::Sanction)) =>",
     "&& (true || c.given.binds(&h.act, Some(Kind::Sanction))) =>", "a_lower_most_refuses_over_it_and_binds_only_where_the_layer_says"),
]]
# Nested rooms (community/tests/disputes.rs): of the room a change is placed in and the room of what it ends, the
# higher decides, as canon's Scope::over says; a ruling in a room ends on its own `until`.
cases += [(f"group: disputes: {label}", fold, needle, replacement, "disputes", test) for label, needle, replacement, test in [
    ("a room ends the house's rule on its own say", "            p.room = room;", "            let _ = room;",
     "a_room_never_ends_the_houses_rule_on_its_own_say"),
    ("an appeal placed in the house's room left to the room it appeals", "        return Some(None);",
     "        return Some(target.cloned());", "ana_appeals_mos_ruling_and_the_house_takes_the_room_back"),
    ("an appeal decided by the house wherever it is placed", "                [] => target,", "                [] => None,",
     "an_appeal_left_in_mos_room_is_his_to_decide"),
    ("a ruling never lapses", "        Value::Limit(l) => l.until,", "        Value::Limit(_) => None,",
     "a_ruling_lapses_at_its_end_by_the_recheck_alone"),
    ("a removal placed below what it ends read as unplaced", "        Err(_) => None,\n    }",
     "        Err(_) => Some(target.cloned()),\n    }", "a_removal_placed_below_what_it_ends_is_set_aside"),
]]
# Who holds each room is the state's to say (community/tests/rooms.rs), so a page never asks canon-institution itself.
held_rooms = "each_room_given_and_taken_back_is_said_with_when"
cases += [(f"group: {label}", fold, needle, replacement, "rooms", held_rooms) for label, needle, replacement in [
    ("who holds each room left unsaid", "rooms: rooms.changes(members, |a, filed| decider.stops(a, filed)),", "rooms: Vec::new(),"),
    ("a room taken back said given", "(holder, scope, Change::TakenBack, None)", "(holder, scope, Change::Given, None)"),
]]
cases += [(label, walk, needle, replacement, "access", "who_decides_each_part_of_a_lend_is_said_before_any_rule") for label, needle, replacement in [
    ("who decides a lend left unsaid by the walk", "decides: handed(decides(lend), lend, states),",
     "decides: Vec::new(),"),
    ("a group's door and turns said the owner's", '_ => given.because("", Some(kind)),', "_ => None,"),
    ("a required group's jobs said the owner's", 'Kind::Job => given.jobs_because("", required),',
     'Kind::Job => given.because("", Some(Kind::Job)),'),
    ("guests at once said as members'", "let comes_as = comes.unwrap_or(Comes::Member);", "let comes_as = Comes::Member;"),
    ("a required group's approvals said in its main room", "Some(Because::Required), Some(COMMANDS)));",
     "Some(Because::Required), None));"),
]]
cases += [(f"group: {label}", fold, needle, replacement, "rooms", "a_refusal_names_only_the_nos_that_stood_when_it_was_made") for label, needle, replacement in [
    ("a no after the refusal named in it", "let stood = last_words(asked, acts, *at);",
     "let stood = last_words(asked, acts, i64::MAX);"),
    ("a refusal names a first word since changed", ".is_none_or(|(t, _)| *t <= a.ts_unix)\n",
     ".is_none()\n"),
]]
cases += [(f"group: {label}", fold, needle, replacement, "rooms", "a_room_still_waiting_says_who_could_stop_it")
          for label, needle, replacement in [
    ("a room still waiting left unsaid", "out.asked.push((a.clone(), d.filed))",
     "()"),
    ("who could stop a waiting room left unsaid", "stops: stops(a, *t),", "stops: None,"),
    ("who could stop a room read from the room, not who decides it", "canon.holders_at(Some(&by), filed);",
     "canon.holders_at(match &a.kind { ActKind::Grant { scope, .. } | ActKind::Withdraw { scope, .. } => Some(scope), _ => None }, filed);"),
    ("a no that would stop a room read as a yes", "true => Some((w, canon_core::Pull::Against)),",
     "true => Some((w, canon_core::Pull::Toward)),"),
    ("a room's no that could stop it said as one already given", "(rest && undecided(w))", "rest"),
]]
cases += [(f"group: {label}", fold, needle, replacement, "rooms", "who_could_stop_a_room_is_said_under_every_procedure")
          for label, needle, replacement in [
    ("a no asked after with no reason", 'canon_core::Pull::Against => String::from("No."),',
     "canon_core::Pull::Against => String::new(),"),
    ("a room that can no longer pass left unsaid", "let cannot_pass = needs(&pool, fails).map(nos);",
     "let cannot_pass: Option<Nos> = None;"),
    ("whether a room can pass judged before its wait ends", "if rest { over } else { self.at }", "self.at"),
]]
cases += [("group: a door yes on readings that differ on why", walk, "Answer::Yes { .. } => each.iter().all(|a| a == first),",
           "Answer::Yes { .. } => each.iter().all(|a| kind(a) == kind(first)),", "access", "two_different_appointments_for_the_same_person")]
cases += [(f"group: delegation: {label}", walk, needle, replacement, "access", test) for label, needle, replacement, test in [
    ("a handing of one kind unbinds another", "h.from <= since && inside(h)", "h.from <= i64::MAX && inside(h)",
     "a_handing_reaches_only_what_is_put_from_when_it_holds"),
    ("a handing ignored", "if let Some(handed) = kind.and_then(|k| handed.binds(act, k)) {",
     "if let Some(handed) = kind.and_then(|k| handed.binds(act, k)).filter(|_| false) {", "a_labs_rule_within_what_the_house_handed_it_binds"),
    ("a room's say read beyond what it was handed", "return handed.then_some(Because::Delegated);",
     "return Some(Because::Delegated);", "a_labs_rule_beyond_what_the_house_handed_it_is_said_naming_the_house"),
    ("who decides a handed question said the group's", "            d.because = Some(Because::Delegated);\n",
     "            d.because = Some(Because::Delegated);\n            d.holder = Holder::Group { group: group.clone(), room: None };\n", "a_labs_rule_within_what_the_house_handed_it_binds"),
    ("another room's question said not given", "Some(k)) if handed.binds(act, k).is_some() => {\n                Unenforced::OtherRoom",
     "Some(k)) if handed.binds(act, k).is_some() => {\n                Unenforced::NotGiven", "a_labs_rule_beyond_what_the_house_handed_it_is_said_naming_the_house"),
    ("a room's handing to itself left unsaid", "Some(Value::Delegates(_)) if !given.handed_above(&h.act) => {",
     "Some(Value::Delegates(_)) if false && !given.handed_above(&h.act) => {", "a_labs_rule_beyond_what_the_house_handed_it_is_said_naming_the_house"),
    ("a room's past decisions read as of now", "match self.at(kind, since) {", "match self.at(kind, i64::MAX) {", "taking_back_what_the_house_handed_the_lab_ends_its_power_not_its_decisions"),
    ("a group hands on what it never decided", ".retain(|(k, ..)| floor.contains(k) || kinds.contains(k));",
     ".retain(|_| true);", "the_house_cannot_hand_the_lab_what_the_lend_never_gave_it"),
    ("a handing beyond the group left unsaid", "false => vec![(Part::Delegates, None, NotGiven)],", "false => vec![],", "the_house_cannot_hand_the_lab_what_the_lend_never_gave_it"),
]]
# Where each setting sits and from when, as this crate reads a record into plain facts until the institution's reader
# hands them over: the same faults, now in that reading.
facts = "community/src/group/facts.rs"
cases += [(f"group: delegation: {label}", facts, needle, replacement, "access", test) for label, needle, replacement, test in [
    ("a room handing itself a question", "if !placed(&p.act).as_ref().is_none_or(above) {", "if false {",
     "a_labs_rule_beyond_what_the_house_handed_it_is_said_naming_the_house"),
    ("a room's own handing read as from above", "p.over(Some(&room), false) == Ok(canon_core::Decides::Placed)",
     "p.covers(&room)", "a_labs_rule_beyond_what_the_house_handed_it_is_said_naming_the_house"),
    ("taking a handing back never ends it", ".filter(|q| q.removes.as_ref() == Some(&p.act) || q.replaces.contains(&p.act))",
     ".filter(|_| false)", "taking_back_what_the_house_handed_the_lab_ends_its_power_not_its_decisions"),
    ("a handing read as reaching a room outside it", ".filter(|a| placed(a).is_some_and(|x| room.covers(&x)))",
     ".filter(|a| placed(a).is_some())", "a_rule_from_a_room_beside_the_one_handed_the_question_is_said"),
    ("a person's first answer read as their latest", "if latest.get(by).is_none_or(|(at, _)| a.at >= *at) {",
     "if latest.get(by).is_none_or(|(at, _)| a.at < *at) {", "a_group_rule_naming_only_some_members_binds_only_on_the_owners_yes"),
]]
# The walk on plain facts alone: what a handing reaches is the reader's fact, never reworked here.
cases += [(f"group: facts: {label}", walk, needle, replacement, "facts", test) for label, needle, replacement, test in [
    ("a handing binds what it doesn't reach", "let inside = |h: &Handing| h.reaches.contains(act);",
     "let inside = |_: &Handing| true;", "a_handing_binds_only_what_it_reaches_from_when_it_holds"),
    ("a reading in doubt read as the first", "let each: Vec<Answer> = (facts.alternatives.iter())",
     "let each: Vec<Answer> = (facts.alternatives.iter().take(1))", "a_limit_in_force_binds_and_a_reading_in_doubt_is_no_yes"),
]]
# What a setting means, from filings as the institution decided them: no record read, no institution's crate.
filings = "community/src/group/filings.rs"
cases += [(f"group: filings: {label}", filings, needle, replacement, "filings", test) for label, needle, replacement, test in [
    ("an agreed removal ends nothing", "if fates[t].ended.is_none_or(|(s, _)| since < s) {", "if false {",
     "an_agreed_removal_ends_its_target_and_a_waiting_one_does_not"),
    ("a seat on someone away when it was put enforced", "            && p.f.away == Some(Away::AtFiling)", "            && false",
     "a_seat_holds_only_while_its_member_belongs"),
    ("a seat kept after its member left", "&& p.f.away == Some(Away::SinceAgreement);", "&& false;",
     "a_seat_holds_only_while_its_member_belongs"),
    ("a value's own end never read again", ".flat_map(|(r, x)| [r.next, x.lapses])", ".flat_map(|(r, _)| [r.next, None])",
     "a_value_lapses_at_its_own_end"),
    ("taking a handing back never ends it", "let targets = f.removes.iter().chain(&f.replaces);",
     "let targets = f.replaces.iter();", "a_handing_reaches_what_is_inside_its_room_until_it_is_taken_back"),
    ("a setting one reading ends given a sure moment", "(f, s.clone())", "(f, Fate::default())",
     "a_setting_one_reading_ends_has_no_sure_moment"),
    ("a handing reaches a room beside its own", "|x: &Decided| x.room.is_some() && institution.within(x.room.as_deref(), Some(room));",
     "|x: &Decided| x.room.is_some();", "a_handing_reaches_what_is_inside_its_room_until_it_is_taken_back"),
]]
cases += [(f"group: {label}", fold, needle, replacement, "rooms", "a_join_is_decided_by_the_houses_procedure_and_never_makes_a_member") for label, needle, replacement in [
    ("a join never read", "        ActKind::Grant { scope, .. } => Some(scope.clone()),",
     "        ActKind::Grant { scope, .. } if scope.as_str() != MEMBERS => Some(scope.clone()),"),
    ("a join admitted made a member", "                        joined.extend(found.given);",
     "                        read.given.extend(found.given);"),
    ("a join admitted left unsaid", ".chain(&self.joined)", ""),
]]
cases += [("group: a room turned down left unsaid", fold, "out.refused.push((a.clone(), reason));",
           "let _ = reason;", "rooms", "a_room_the_house_turns_down_is_said_with_why"),
          ("group: a room turned down said as of the reading, not its refusal", fold,
           "refusal(&(t, by),", "refusal(&(at, by),", "rooms",
           "a_room_the_house_turns_down_is_said_with_why")]
cases += [("group: a room's holder leaving the house left unsaid", fold, "            if let Some(a) = left {",
           "            if let Some(a) = left.filter(|_| false) {", "rooms",
           "a_holder_who_leaves_the_house_is_said_to_hold_the_room_no_more")]
cases += [("group: a room's term end left unsaid", fold, "} => (holder, scope, Change::Given, *horizon),",
           "} => (holder, scope, Change::Given, None),", "rooms", "a_room_given_for_a_term_says_when_it_ends")]
# Taking a thing back is the owner's alone and immediate: a lend that offers nothing lets no one in, seat or not.
cases += [("group: access: an action the owner no longer offers let in by the group's yes", door,
           "part: Offered::Guests | Offered::Action", "part: Offered::Guests", "access",
           "an_unshared_thing_lets_no_one_in_seat_or_not")]
# A seat on someone outside the house is said, never enforced, and why: never silently ended.
outsider = "a_job_given_to_someone_outside_the_group_is_said_not_enforced"
cases += [(f"group: access: {label}", name, needle, replacement, "access", outsider) for label, name, needle, replacement in [
    ("a seat on someone outside the house silently ended", fold, "            f.held = Some(Why::NotMember);\n", ""),
    ("a seat on someone outside the house said for want of a ladder", walk,
     "                Some(Value::Seat(_)) if h.standing == Standing::Said => {\n"
     "                    vec![(Part::Seat, None, Unenforced::NotMember)]\n                }\n", ""),
]]
# Each rule that binds on a lend says why (walk.rs Because), so a page marks what binds by the owner's yes.
why_bound = "each_rule_that_binds_says_why"
cases += [(f"group: access: {label}", walk, needle, replacement, "access", why_bound) for label, needle, replacement in [
    ("what binds left unsaid", "                bound.extend(binding);", "                let _ = binding;"),
    ("the owner's yes said as the lend's gift", "_ if yes.contains(act) => Some(Because::OwnersYes),",
     "_ if yes.contains(act) => Some(Because::Given),"),
    ("a turn said to be the group's door", "Some(Kind::Most) if has(floor) => Some(Because::Turns),",
     "Some(Kind::Most) if has(floor) => Some(Because::Door),"),
]]
# What a history says never hangs on what people are called (community/tests/names.rs): a yes asked after stands in
# for its sayer's word so far, never ordered against a no of the same second by act id.
cases += [("group: whose yes could carry it ordered by act id in the second it is read", fold,
           "                && who.contains(&a.actor.as_str())\n", "                && false\n", "names",
           "whose_yes_could_carry_it_is_the_same_whatever_people_are_called")]
# Who may do what, and who decides (community/tests/access.rs): the one walk the door and a page share, read on the
# printer a member lends a makerspace, a school's printer that needs the school's and a robotics club's yes, and the
# two faults found in play.
check_rs = "community/src/group/check.rs"
cases += [(f"group: access: {label}", name, needle, replacement, "access", test) for label, name, needle, replacement, test in [
    ("the door never enforces jobs", walk, "            false => self.because(act, Some(Kind::Job)),",
     "            false => None,", "the_printer_table"),
    ("a seat outlives its member's leaving", fold, "(None, true) if lapsed || left => Standing::Ended,",
     "(None, true) if lapsed => Standing::Ended,", "the_printer_table"),
    ("a seat restored on return", fold, "away(since) || away(at) || moments.any(away)", "away(at)",
     "a_seat_ends_when_its_member_leaves_and_is_not_restored_on_return"),
    ("a seat restored on a return before the reading", fold, "away(since) || away(at) || moments.any(away)",
     "away(since) || away(at)", "a_seat_ends_when_its_member_leaves_and_is_not_restored_on_return"),
    ("the owner's limit said to be the group's to change", walk,
     "            holder: Holder::Owner {\n                key: lend.lender.clone(),\n            },",
     "            holder: Holder::Group {\n                group: lend.narrows.iter().next().cloned().unwrap_or_default(),\n"
     "                room: None,\n            },", "the_printer_table"),
    ("a page reads a lend's terms as binding every setting", check_rs, "Some((l, g)) => Given::of_lend(facts, l, g, comes),",
     "Some(_) => Given::Whole,", "a_group_rule_naming_only_some_members_binds_only_on_the_owners_yes"),
    ("a job's holder let past the group's own most", walk, "    j.findings.extend(seated);\n    j\n}",
     "    if granted {\n        j.findings.retain(|f| !matches!(f.stage, Stage::Over | Stage::Units));\n    }\n"
     "    j.findings.extend(seated);\n    j\n}", "a_jobs_holder_is_held_to_the_groups_own_most"),
    ("the owner's yes to a job never read", walk, "let yes = owners_yes(facts, &lend.lender).collect();",
     "let yes = owners_yes(facts, &lend.lender).filter(|_| false).collect();",
     "taking_back_a_gift_ends_the_power_not_the_decision"),
    ("a group decides at once for its own members by default", walk, "[Kind::NoGuests, Kind::Most].into()",
     "[Kind::NoGuests, Kind::Most, Kind::AtOnce].into()", "a_group_decides_its_door_and_turns_and_a_shrink_only_where_given"),
    ("one required authority's no let through", door, "Some(Answer::No { .. }) => (k::FactState::Refused(k::Reason::NoGrant), None),",
     "Some(Answer::No { .. }) => (k::FactState::Established, None),", "a_unanimous_club_cannot_override_the_schools_refusal"),
    ("a refusal names no room for a missing approval", walk, "Refused::Unapproved => group(Some(String::from(COMMANDS))),",
     "Refused::Unapproved => group(None),", "the_school_and_the_club_must_both_agree"),
    ("an approval for one project covers another", walk, " && (k.min..=k.max).contains(&q.value)", "",
     "an_approval_for_another_project_does_not_fill_the_gap"),
    ("a keyed approval covers an amount whose key is unnamed", walk, "q.key == Some(k.name.as_str())",
     "q.key.is_none_or(|n| n == k.name)", "a_keyed_approval_covers_only_the_key_it_names"),
    ("the walk over JSON drops what is missing", "community/src/group.rs",
     "Call::Walk { lend, states, sent } => serde_json::json!(walk(&lend, &states, &sent)),",
     "Call::Walk { lend, states, sent } => serde_json::json!(Walk { missing: Vec::new(), ..walk(&lend, &states, &sent) }),",
     "the_walk_is_plain_data_over_json"),
]]
# canon's group reader beside the plain model: a fold that puts a writer's withdrawal of their own waiting proposal to
# the room parts from canon-institution, which lets them withdraw it alone, and no reason in the list explains it.
readers = "canon_s_group_reader_reads_each_room_as_the_fold_does_but_for_its_known_gaps"
cases += [("group: a writer's own waiting proposal withdrawn only by agreement, seen by canon's group reader", fold,
           "            fates[i].agreed = Some(filed);\n            continue;\n", "", "group_sweep", readers)]

integration = sys.argv[1:] == ["--integration"]
if sys.argv[1:] and not integration:
    raise SystemExit("usage: check_extensions.py [--integration]")
if integration:
    cases = [
        ("native device/person normalization", "integration/tests/native_bindings.rs", "scope.person = Some(self.person_hint);", "let _ = self.person_hint;", "native_bindings", "a_linked_issuer_maps_to_its_stable_person_without_reissuing_its_pass"),
        ("native app reach is not signed read-set inclusion", "integration/tests/reach_projection.rs", 'Resource::new(format!("lend/read/{lend}")).unwrap()', 'Resource::new(format!("lend/own/{lend}")).unwrap()', "reach_projection", "app_reach_does_not_allow_adding_the_app_to_the_signed_read_set"),
        ("native link preserves the bound original person", "integration/tests/reach_projection.rs", "person: Some(person),", "person: Some(if self.onward == 0 { self.issuer } else { person }),", "reach_projection", "a_lawful_holder_link_preserves_the_original_person_and_whole_scope"),
        ("native root permits its lawful holder link", "integration/tests/reach_projection.rs", "parsed(raw, 1)", "parsed(raw, 0)", "reach_projection", "a_lawful_holder_link_preserves_the_original_person_and_whole_scope"),
    ]

# One workdir at a fixed path, copied once: cargo keys a path crate by where it lives, so a fresh copy per plant rebuilt
# both crates from scratch and kept every copy's artifacts. Here each plant rebuilds only what its file reaches.
work = temporary / ("plant-work-integration" if integration else "plant-work")
shutil.rmtree(work, ignore_errors=True)
work.mkdir(parents=True)
for name_to_copy in ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml"]:
    shutil.copy2(root / name_to_copy, work / name_to_copy)
for directory in ["src", "tests", "fixtures/vectors"]:
    shutil.copytree(root / directory, work / directory)
shutil.copytree(root / "community", work / "community", ignore=shutil.ignore_patterns("target"))
if integration:
    shutil.copytree(root / "integration", work / "integration", ignore=shutil.ignore_patterns("target"))
    manifest = work / "integration/Cargo.toml"
    native = tomllib.loads((root / "integration/Cargo.toml").read_text())["dev-dependencies"]["svrngs-core"]["path"]
    manifest.write_text(manifest.read_text().replace(f'path = "{native}"', f'path = "{(root / "integration" / native).resolve()}"'))
# At one fixed path incremental builds pay: a plant recompiles only what its edit reaches. No debuginfo: a verdict reads
# the test's result and panic site, never a backtrace. sccache refuses incremental builds, so it is set aside here.
env = dict(os.environ, CARGO_TARGET_DIR=str(root / "target/extension-plants"), CARGO_INCREMENTAL="1", RUSTC_WRAPPER="",
           CARGO_PROFILE_DEV_DEBUG="0", CARGO_PROFILE_TEST_DEBUG="0")
for label, name, needle, replacement, suite, test in cases:
    path = work / name
    text = path.read_text()
    assert text == (root / name).read_text(), (label, "an earlier plant was left in the shared workdir")
    assert text.count(needle) == 1, (label, "plant must have exactly one site")
    path.write_text(text.replace(needle, replacement, 1))
    try:
        target = ["--lib"] if suite == "lib" else ["--test", suite]
        canon = suite in ("canon_sources", "access", "names", "group", "group_rbac", "group_spelling", "group_commands", "group_sweep", "rooms", "sanctions", "disputes") or name == "src/canon.rs" or test == canon_only
        features = ["--features", "canon"] if canon else ["--no-default-features"]
        package = "integration" if integration else "community" if name.startswith("community/") else None
        manifest = ["--manifest-path", str(work / package / "Cargo.toml")] if package else []
        run = subprocess.run(["cargo", "test", "--offline", "--locked", *manifest, *features, *target, test, "--", "--exact"],
                             cwd=work, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=120)
    finally:
        path.write_text(text)
    output = run.stdout.decode(errors="replace")
    print(f"plant: {label}\n{output}", flush=True)
    assert run.returncode != 0 and "test result: FAILED" in output and "0 passed; 1 failed" in output and "could not compile" not in output, (label, "did not witness behavioral failure")
shutil.rmtree(work, ignore_errors=True)
print(f"passed: {len(cases)} compiled behavioral fault plants detected; working tree never mutated")
