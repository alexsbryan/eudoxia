#!/usr/bin/env python3
"""Watch independent behavioral controls fail on compiled, isolated fault plants."""
from pathlib import Path
import os
import shutil
import subprocess
import tempfile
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

# The whole chain (community/tests/chain.rs): a house's record read by canon through src/canon.rs `values`, narrowed by
# community/src/lend/house.rs. One fault for each law a chain story tells; the sweeps must catch some on their own.
house = "community/src/lend/house.rs"
sweep = "no_single_act_by_anyone_without_a_seat_changes_what_a_lend_allows"
status = "Some(c) if !matches!(c.status(), canon_core::Status::Active) => {\n                Some(Unheld::NotInForce)\n            }\n"
unpinned = "Some(_) if !counted.iter().any(|c| c.id == id && named(c)) => Some(Unheld::Unpinned),\n"
chain = [
    ("an unpinned value counts", "src/canon.rs", unpinned, "",
     "the_agent_that_drafted_a_rule_cannot_add_a_second_value_to_it_after_adoption_even_backdated"),
    ("the sweep: an unpinned value counts", "src/canon.rs", unpinned, "", sweep),
    ("a later value counts", "src/canon.rs", unpinned, "", "a_value_written_later_holds_nothing_whoever_writes_it_and_whichever_way_it_points"),
    ("a value pinned by nothing in particular", "src/canon.rs", "pinned(c) == Some(pin(kind, body).as_str())", "pinned(c).is_some()",
     "the_agent_that_drafted_a_rule_cannot_add_a_second_value_to_it_after_adoption_even_backdated"),
    ("a draft is called no rule", "src/canon.rs", "None if counted.iter().any(|c| c.id == id && commits(c)) => Some(Unheld::NotInForce),\n", "",
     "an_agents_draft_binds_nothing_until_both_seats_adopt_it_then_binds_the_next_request"),
    ("a superseded rule's value counts", "src/canon.rs", status, "", "a_superseding_value_holds_only_once_the_supersession_is_adopted"),
    ("a retracted rule's value counts", "src/canon.rs", status, "", "the_agent_that_drafted_an_adopted_rule_cannot_lift_it_alone"),
    ("a forged act is read", "src/canon.rs", ".filter(|a| !unverified.contains(&a.id))", ".filter(|_| true)",
     "in_a_signed_house_a_forged_name_counts_for_nothing_and_freezes_nothing"),
    ("the recheck names a moment already read", "src/canon.rs", "        .chain(institution.next)\n        .filter(|t| *t > at)", "        .chain(institution.next)\n        .filter(|t| *t >= at)",
     "an_act_dated_ahead_counts_only_from_its_date_and_the_reading_says_when_to_look_again"),
    ("a rule whose value did not arrive reads as setting nothing", "src/canon.rs", "return Err(CanonError::Missing(c.id.to_string()));",
     "let _ = CanonError::Missing(c.id.to_string());", "a_rule_in_force_whose_value_did_not_arrive_closes_the_reading"),
    ("one citation per field, the first value's", house, "    for (i, t) in applies {", "    for (i, t) in applies.into_iter().take(1) {",
     "narrowing_agrees_with_a_plain_model_over_a_complete_small_grid"),
    ("at once widens", house, "o.limit.is_none_or(|l| *n < l)", "true", "a_house_value_never_widens_what_the_lender_offers"),
    ("a use runs longer", house, "o.longest.is_none_or(|l| *n < l)", "true", "a_house_value_never_widens_what_the_lender_offers"),
    ("more guest slots", house, "*n < o.guest_slots", "true", "a_house_value_never_widens_what_the_lender_offers"),
    ("members replaced, not met", house, "Some(had) => had.intersection(m).cloned().collect(),", "Some(_) => m.clone(),",
     "a_house_value_never_widens_what_the_lender_offers"),
    ("the grid: members replaced, not met", house, "Some(had) => had.intersection(m).cloned().collect(),", "Some(_) => m.clone(),",
     "narrowing_agrees_with_a_plain_model_over_a_complete_small_grid"),
    ("guests turned back on", house, "if t.guests == Some(false) {\n            o.guests = false;",
     "if t.guests.is_some() {\n            o.guests = t.guests == Some(true);", "a_house_value_never_widens_what_the_lender_offers"),
    ("a value for another lend applies", house, ".filter(|(_, t)| t.sets(name, thing) != Some(false))", ".filter(|_| true)",
     "a_value_for_another_lend_leaves_this_one_as_lent"),
    ("the narrower does not hold", house, "o.limit.is_none_or(|l| *n < l)", "o.limit.is_none_or(|l| *n != l)",
     "two_values_in_force_the_narrower_holds_field_by_field_and_each_names_its_own_rule"),
]
cases += [(f"chain: {label}", name, needle, replacement, "chain", test) for label, name, needle, replacement, test in chain]
# A house whose carrier keeps who belongs (community/tests/members.rs): when it opted in, and what it agreed from then.
# When the house opted in, and how that can be undone, is canon's (canon_institution::adopted); its plants are
# canon's. What eudoxia reads from canon's reading is planted here.
members = [
    ("a house not yet opted in is never read again unless its record changes",
     "let recheck = next.map_or(Recheck::OnSourceChange, Recheck::Before);",
     "let recheck = next.map_or(Recheck::OnSourceChange, |_| Recheck::OnSourceChange);",
     "a_house_not_yet_opted_in_says_when_to_read_again"),
]
members += [
    ("a pin anywhere in a rule names its value", "let named = |c: &Act| pinned(c) == Some(pin(kind, body).as_str());",
     "let named = |c: &Act| serde_json::to_string(&c.kind).is_ok_and(|k| k.contains(&pin(kind, body)));",
     "a_pin_quoted_in_a_rules_words_but_not_its_source_names_no_value"),
    ("a draft's missing value closes the reading",
     "if missing\n            && projection\n                .get(&c.id)\n                .is_some_and(|r| matches!(r.status(), canon_core::Status::Active))\n", "if missing\n",
     "a_rule_in_force_whose_value_is_missing_closes_the_reading_rather_than_lift_it"),
    ("a value of another kind is missed", 'alloc::format!("{kind}:sha256:")', 'alloc::format!(":sha256:")',
     "a_rule_in_force_whose_value_is_missing_closes_the_reading_rather_than_lift_it"),
    ("the evidence leaves out the acts", "&(arrangements.boundary, effects, pending, read),", "&(arrangements.boundary, effects, pending, read.len()),",
     "the_reading_names_its_evidence_so_two_records_alike_in_size_and_newest_act_differ"),
    ("the evidence depends on the order facts were stated", "    effects.sort();\n", "",
     "the_reading_names_its_evidence_so_two_records_alike_in_size_and_newest_act_differ"),
    ("a consent wait is not a reason to read again", "        .chain(institution.next)\n", "",
     "a_consent_wait_names_the_moment_it_ends_as_when_to_read_again"),
]
cases += [(f"members: {label}", "src/canon.rs", needle, replacement, "members", test) for label, needle, replacement, test in members]
cases.append(("members: a value cited though another is narrower still", house, "o.limit == Some(n)", "o.limit <= Some(n)", "members",
              "values_that_narrow_a_field_alike_are_all_cited_whatever_their_order"))

# One judgment for page, door and app (community/src/lend/house/decide.rs), held to its conformance vectors.
decide = "community/src/lend/house/decide.rs"
judged = [
    ("the lender's own use is narrowed", "(Who::Lender, _) => Verdict::Inapplicable,\n        (_, Some(op))", "(Who::Lender, _) => verdict,\n        (_, Some(op))", "the_doors_cases_answer_as_the_vectors_say"),
    ("a holed chain is read as whole", "if !slice.complete && !slice.acts.is_empty() {", "if false {", "the_doors_cases_answer_as_the_vectors_say"),
    ("a missing value is said as unread", "CanonError::Missing(_) => (Verdict::Unknown(Reason::Missing), None, Vec::new()),",
     "CanonError::Missing(_) => (Verdict::Unknown(Reason::Unread), None, Vec::new()),", "the_doors_cases_answer_as_the_vectors_say"),
    ("a value for another lend this build can't read shuts this one", "Err(_) if !other => unreadable.push", "Err(_) if other || !other => unreadable.push",
     "the_doors_cases_answer_as_the_vectors_say"),
    ("the last place is let in", "if c >= u32::from(l.get())", "if c > u32::from(l.get())", "the_doors_cases_answer_as_the_vectors_say"),
    ("a NaN count is read as none", '        deserialize_with = "present",\n', "", "airlocks_cases_answer_as_the_vectors_say"),
    ("a wait counts from the rule's writing", "canon_institution::waits(r, filed,", "canon_institution::waits(r, c.ts_unix,",
     "the_reviewers_page_inputs_answer_as_the_vectors_say"),
    ("its writer is waited on", "**a != writer && !answered", "!answered", "the_reviewers_page_inputs_answer_as_the_vectors_say"),
    ("a rule from before the opt-in is put to the room", "if c.ts_unix <= r.boundary => Some(Why::TooEarly)", "if false => Some(Why::TooEarly)",
     "the_doors_cases_answer_as_the_vectors_say"),
    ("a replaced rule reads as agreed", "(Some(Status::Superseded { .. }), _) => State::NotInEffect(Why::Superseded),",
     "(Some(Status::Superseded { .. }), _) => State::Agreed,", "the_doors_cases_answer_as_the_vectors_say"),
    ("the evidence fingerprint leaves out the acts", "to_vec(&(set, slice.complete, unsure))", "to_vec(&(set.len(), slice.complete, unsure))",
     "airlocks_cases_answer_as_the_vectors_say"),
    ("readings compared by verdict alone", "(b.verdict, &b.offer, &b.instead, &b.given)\n                == (a.verdict, &a.offer, &a.instead, &a.given)", "b.verdict == a.verdict",
     "the_unsure_cases_answer_as_the_vectors_say"),
    ("an unsure entry dropped from every reading", "            .chain(extra.iter().copied())\n", "", "the_unsure_cases_answer_as_the_vectors_say"),
    ("the first reading picked", "match answers.first().filter(alike) {", "match answers.first() {", "the_unsure_cases_answer_as_the_vectors_say"),
    ("a rule shown as one reading holds it", "if each.iter().all(|p| *p == Some(first)) {", "if true {", "the_unsure_cases_answer_as_the_vectors_say"),
    ("an operation no rule governs is judged as admission", "return judged(Verdict::Unknown(Reason::Unsupported));", "return judged(Verdict::Permitted);",
     "airlocks_cases_answer_as_the_vectors_say"),
    ("an opt-in's quiet days not said", "m.deadline = ends.into_iter().filter(|t| *t > at).min();", "m.deadline = None;",
     "the_arrangements_answer_as_the_vectors_say"),
    ("a removal waiting said as agreed", "            AdmissionState::Proposed => State::Proposed,\n", "            AdmissionState::Proposed => State::Agreed,\n",
     "the_arrangements_answer_as_the_vectors_say"),
    ("a removal's deciders left out", "        m.electorate = keys(&electorate);\n", "", "the_arrangements_answer_as_the_vectors_say"),
    ("majority said as unanimous", "Ratify::Majority => Procedure::Majority,", "Ratify::Majority => Procedure::Unanimous,",
     "the_doors_cases_answer_as_the_vectors_say"),
    ("the procedure read as at the opt-in", "procedure_at(Some(room), at);", "procedure_at(Some(room), r.boundary).filter(|_| false);",
     "the_doors_cases_answer_as_the_vectors_say"),
    ("an objection said as no longer able to carry", "if let Some(by) = key(by) {", "if let Some(by) = key(by).filter(|_| false) {",
     "the_doors_cases_answer_as_the_vectors_say"),
    ("who said no left out", ".filter(against)", ".filter(against).take(0)", "the_arrangements_answer_as_the_vectors_say"),
    ("the rule that replaced one not said", "p.replaced_by = Some(by.to_string());", "let _ = by;", "the_doors_cases_answer_as_the_vectors_say"),
    ("more yeses counted than carry it", "            fewest = less;\n", "", "the_arrangements_answer_as_the_vectors_say"),
    ("a yes in another's place not counted", "fewest.contains(p) || swap(p)", "fewest.contains(p) || (swap(p) && false)",
     "the_arrangements_answer_as_the_vectors_say"),
    ("the unreadable rule not named", "Err(_) if !other => unreadable.push(v.commitment),", "Err(_) if !other => unreadable.push(String::new()),",
     "the_doors_cases_answer_as_the_vectors_say"),
    ("an agreed rule that can't be followed said as not in effect", "state: State::AgreedUnfollowable(bad),", "state: State::NotInEffect(bad),",
     "the_doors_cases_answer_as_the_vectors_say"),
    ("an unsure opt-in shown as the first reading holds it", "out.opt_in = merged(&answers, |a| &a.opt_in);",
     "out.opt_in = answers.first().map(|a| a.opt_in.clone()).unwrap_or_default();", "the_unsure_cases_answer_as_the_vectors_say"),
    ("a member's permission said as unconditional", "(Verdict::Permitted, Who::Member(k)) => Some(Given::Standing {",
     "(Verdict::Permitted, Who::Member(k)) if k.is_empty() => Some(Given::Standing {", "the_doors_cases_answer_as_the_vectors_say"),
    ("a guest's permission said as unconditional", "(Verdict::Permitted, Who::Guest) => Some(Given::Visit),", "(Verdict::Permitted, Who::Guest) => None,",
     "airlocks_cases_answer_as_the_vectors_say"),
    ("readings that disagree keep one reading's condition", "    out.given = given(out.verdict, &question.who, &relied);\n", "",
     "the_unsure_cases_answer_as_the_vectors_say"),
    # The curator run: each refusal an operation kept for a role has, and what a permission stands on.
    ("a role nobody holds lets everybody", "return Err(Reason::NobodyHolds);",
     "return Ok(Active { role: role.role.clone(), appointment: None, accepted: None });", "the_curator_run_answers_as_the_vectors_say"),
    ("a withdrawal said as nobody holding the role", "return Err(Reason::Withdrawn);", "return Err(Reason::NobodyHolds);",
     "the_curator_run_answers_as_the_vectors_say"),
    ("an appointment on acceptance takes effect unaccepted", "None => role.awaiting.push(seat),", "None => role.holders.push(seat),", "the_curator_run_answers_as_the_vectors_say"),
    ("an earlier acceptance counts for a fresh appointment", "                    && body.get(\"appointment\").and_then(Value::as_str) == Some(appointment)\n", "",
     "the_curator_run_answers_as_the_vectors_say"),
    ("a role taken up under another appointment counts", "taken.iter().find(now)", "taken.iter().next()",
     "the_curator_run_answers_as_the_vectors_say"),
    ("a role taken up before its acceptance counts once accepted", "a.appointment.as_ref() == Some(&h.appointment) && h.accepted == a.accepted",
     "a.appointment.as_ref() == Some(&h.appointment)",
     "the_curator_run_answers_as_the_vectors_say"),
    ("an appointment under a replaced office counts", "if a.role != office.role || a.under != *id {", "if a.role != office.role {",
     "the_curator_run_answers_as_the_vectors_say"),
    ("a role held but not taken up permits", "None if taken.is_empty() => Err(Reason::NotActivated),",
     "None if taken.is_empty() => Ok(current(held[0])),",
     "the_curator_run_answers_as_the_vectors_say"),
    ("a member not appointed permitted", "    Err(Reason::NotAppointed)\n}", "    Ok(Active { role: role.role.clone(), appointment: None, accepted: None })\n}",
     "the_curator_run_answers_as_the_vectors_say"),
    ("a guest permitted an operation kept for a role", "return judged(Verdict::Refused(Reason::NotAppointed));", "return judged(Verdict::Permitted);",
     "the_curator_run_answers_as_the_vectors_say"),
    ("the house's ceiling not applied", "lender.into_iter().chain(house).min()", "lender.into_iter().min()",
     "the_curator_run_answers_as_the_vectors_say"),
    ("the lender's ceiling not applied", "let lender = lender.iter().map(|c| c.most.value).min();",
     "let lender = lender.iter().map(|c| c.most.value).min().filter(|_| false);", "the_curator_run_answers_as_the_vectors_say"),
    ("the house's lower ceiling said as the lender's", "(Some(h), Some(l)) if h < l => Reason::OverHouse,", "(Some(h), Some(l)) if h < l => Reason::OverLender,",
     "the_curator_run_answers_as_the_vectors_say"),
    ("the most permitted instead said one less", "                value: most,\n", "                value: most - 1,\n",
     "the_curator_run_answers_as_the_vectors_say"),
    ("a permission on a role taken up said as on standing alone", "            active: active.to_vec(),\n", "            active: Vec::new(),\n",
     "the_curator_run_answers_as_the_vectors_say"),
    # Taking a role up: with each change by default, holding enough where a house opts out.
    ("holding enough under every office", "let implied = role.takes_up == TakesUp::Holding && held.len() == 1;",
     "let implied = held.len() == 1;", "taking_a_role_up_answers_as_the_vectors_say"),
    ("holding never enough", "let implied = role.takes_up == TakesUp::Holding && held.len() == 1;",
     "let implied = role.takes_up == TakesUp::Holding && held.is_empty();", "taking_a_role_up_answers_as_the_vectors_say"),
    ("holding by two appointments enough unnamed", "let implied = role.takes_up == TakesUp::Holding && held.len() == 1;",
     "let implied = role.takes_up == TakesUp::Holding && !held.is_empty();", "taking_a_role_up_answers_as_the_vectors_say"),
    ("the role named on the change ignored", "let named = taken.iter().any(|a| a.appointment.is_none());",
     "let named = false && taken.iter().any(|a| a.appointment.is_none());", "taking_a_role_up_answers_as_the_vectors_say"),
    ("a permission on a role named on the change said without its appointment", "appointment: Some(h.appointment.clone()),",
     "appointment: None,", "taking_a_role_up_answers_as_the_vectors_say"),
    ("a role named on the change stands on no acceptance", "        accepted: h.accepted.clone(),\n    };",
     "        accepted: None,\n    };", "taking_a_role_up_answers_as_the_vectors_say"),
    ("an acceptance without its appointment read as the role named", "if question.active.iter().any(unbound) {",
     "if false && question.active.iter().any(unbound) {", "taking_a_role_up_answers_as_the_vectors_say"),
    ("a role's way of taking it up not said", "            takes_up: office.takes_up,\n", "            takes_up: TakesUp::WithEachChange,\n",
     "taking_a_role_up_answers_as_the_vectors_say"),
    ("the request fingerprint takes the clock", "to_vec(&(room.as_str(), question))", "to_vec(&(room.as_str(), question, at))",
     "airlocks_cases_answer_as_the_vectors_say"),
    # What a permission stands on, checked against what the asker's surface verified; who holds a role.
    ("a role believed as given", "*member == m && active.iter().all(resolved)", "*member == m",
     "a_houses_record_reads_and_decides_as_svrngs_did"),
    ("another member's standing believed", "*member == m && active.iter().all(resolved)", "active.iter().all(resolved)",
     "a_houses_record_reads_and_decides_as_svrngs_did"),
    ("any holder said to hold the role", "r.holders.iter().any(|h| h.member == member)", "!r.holders.is_empty()",
     "a_role_is_held_by_whom_the_answer_names"),
    # The access model: alternative grants within a house by default, roles together only where a house says so.
    ("every office keeping an operation required at once", "if active.is_empty() {\n        return judged(Verdict::Refused(nearest(&why)));",
     "if !why.is_empty() {\n        return judged(Verdict::Refused(nearest(&why)));", "the_access_model_answers_as_the_vectors_say"),
    ("roles required together not required", "None => return judged(Verdict::Refused(nearest(&why))),", "None => {}",
     "the_access_model_answers_as_the_vectors_say"),
    ("one role nobody holds said of an operation another role keeps", "why.iter().filter(|r| **r != Reason::NobodyHolds).min()",
     "why.iter().min()", "the_access_model_answers_as_the_vectors_say"),
    # An office written before alternatives keeps its joint meaning; one granting alone is an alternative to it.
    ("an office written without a grant read as granting alone", "            grant: office.grant,\n", "            grant: Grant::Alone,\n",
     "records_written_before_alternatives_answer_as_they_did"),
    ("the joint offices' grant dropped beside an office granting alone", "if !joint.is_empty() {",
     "if !joint.is_empty() && joint.len() == keeping.len() {", "the_access_model_answers_as_the_vectors_say"),
    # An operation its app declares with no amount: asked with none, never a number made up for it.
    ("an operation declared with no amount refused as malformed", "(true, None) if lender.is_empty() => None,",
     "(true, None) if false => None,", "the_access_model_answers_as_the_vectors_say"),
    ("an amount on an operation declared with none read", "(false, Some(a)) if lender.iter()", "(_, Some(a)) if lender.iter()",
     "the_access_model_answers_as_the_vectors_say"),
    ("an operation's declaration taken from a missing ceiling", "let bare = question.offer.no_amount.contains(&op.name);",
     "let bare = lender.is_empty();", "the_access_model_answers_as_the_vectors_say"),
    ("a house ceiling on an operation with no amount ignored", "amount.is_none_or(|a| x.most.unit != a.unit)",
     "amount.is_some_and(|a| x.most.unit != a.unit)", "the_access_model_answers_as_the_vectors_say"),
    # The roles a request is made under, judged whole before any grant.
    ("a role the asker doesn't hold passes beside one that keeps the operation", "if !each.iter().any(Result::is_ok) {",
     "if false && !each.iter().any(Result::is_ok) {", "the_access_model_answers_as_the_vectors_say"),
    ("a set judged by its first role alone", "for a in &question.active {", "for a in question.active.iter().take(1) {",
     "the_access_model_answers_as_the_vectors_say"),
    ("a role no office keeps said as nobody holding it", "let why = if each.is_empty() {", "let why = if false {",
     "the_access_model_answers_as_the_vectors_say"),
    # A shared thing by its identity, never its name; a value written by name keeps its name-wide scope.
    ("a value naming a thing, asked of a lend whose identity is unsaid, passed over",
     "if terms.iter().any(|(t, _)| t.sets(lend, thing).is_none()) {", "if false && terms.iter().any(|(t, _)| t.sets(lend, thing).is_none()) {",
     "the_access_model_answers_as_the_vectors_say"),
    ("a value this build can't read for another thing shuts this one", "Some(Ok(t)) => thing.is_some_and(|q| t != *q),",
     "Some(Ok(_)) => false,", "the_access_model_answers_as_the_vectors_say"),
]
cases += [(f"decide: {label}", decide, needle, replacement, "conformance", test) for label, needle, replacement, test in judged]
cases += [("decide: an absent way of taking a role up read as holding", "community/src/lend/house.rs",
           "    #[default]\n    WithEachChange,\n    /// Holding", "    WithEachChange,\n    #[default]\n    /// Holding", "conformance",
           "taking_a_role_up_answers_as_the_vectors_say")]
# Core RBAC as a conservative extension: decide against an independent reference on every small state.
rbac = "decide_is_core_rbac_on_every_small_state_up_to_renaming"
cases += [(f"core rbac: {label}", decide, needle, replacement, "core_rbac", rbac) for label, needle, replacement in [
    ("a role's grant on another lend counts here", "let here = |t: &Terms| t.sets(lend, thing) == Some(true);",
     "let here = |t: &Terms| t.sets(lend, thing) == Some(true) || t.office.is_some();"),
    ("a session's roles not judged whole", "if !each.iter().any(Result::is_ok) {", "if false && !each.iter().any(Result::is_ok) {"),
]]
house = "community/src/lend/house.rs"
cases += [(f"decide: {label}", house, needle, replacement, "conformance", "the_access_model_answers_as_the_vectors_say") for label, needle, replacement in [
    ("a value naming a thing matched by its name", "(Some(t), Some(q)) => Some(t == q),",
     "(Some(_), Some(_)) => Some(self.lend.as_deref().is_none_or(|l| l == name)),"),
    ("a value written by name narrowed to the thing first asked of", "(None, _) => Some(self.lend.as_deref().is_none_or(|l| l == name)),",
     "(None, q) => Some(q.is_none() && self.lend.as_deref().is_none_or(|l| l == name)),"),
]]
# A house's raw record read and decided as svrngs's door did (record.rs, caution.rs; ported from svrngs door/house.rs).
record = "community/src/lend/house/record.rs"
caution = "community/src/lend/house/caution.rs"
read_back = "a_houses_record_reads_and_decides_as_svrngs_did"
moved = [
    (record, "a founder's say begins with the house, not when they began", "let at = s.joined.unwrap_or(FOUNDED_AT);", "let at = s.joined.unwrap_or(0);"),
    (record, "a leaver keeps their say", "        acts.extend(left);\n", "        drop(left);\n"),
    (record, "an entry for a name two people had counted as the first's", "(Some(one), None) => Ok(one),", "(Some(one), _) => Ok(one),"),
    (record, "an entry dated before the house counted", "if e.ts_unix <= FOUNDED_AT {", "if false && e.ts_unix <= FOUNDED_AT {"),
    (record, "refs this build can't read read as keyed", "Some(_) => return Err(Some(Uncounted::Unreadable)),", "Some(_) => Refs::Keyed,"),
    (record, "an act speaking as someone else counted", "if (act.get(\"actor\"))", "if false && (act.get(\"actor\"))"),
    (record, "a grant of the house's say counted", "if scope == room => {", "if false && scope == room => {"),
    (record, "an undoing of membership counted", "if targets.iter().any(|t| ours.contains(t)) => {", "if false && targets.iter().any(|t| ours.contains(t)) => {"),
    (record, "a position's older `about` not read", "(\"position\", &[\"about\", \"citing\"]),", "(\"position\", &[\"citing\"]),"),
    (record, "an unsure entry read as its first reading", "Some(acts) => Made::Unsure(acts, read, could),", "Some(acts) => Made::Line(Box::new(acts[0].clone()), read),"),
    (record, "a correction not its writer's undoing", "let Some(by) = by.map(human).filter(|_| !targets.is_empty()) else {", "let Some(by) = by.map(human).filter(|_| false) else {"),
    (record, "the simplest fork not told as its two readings", "let simple = forks == 1", "let simple = false && forks == 1"),
    (record, "a forked act never absent", "unsure.push([r, vec![gone]].concat());", "unsure.push([r.clone(), vec![gone, r[0].clone()]].concat()[..1].to_vec());"),
    (record, "an entry not following its writer's last not a gap", "RecordGap::SequenceHole { actor, .. } | RecordGap::WrongPrevious { actor, .. } => {", "RecordGap::SequenceHole { actor, .. } => {"),
    (record, "a fork not said as whose", "(None, Some(name)) => Whose::Forked(name),", "(None, Some(_)) => Whose::Nobody,"),
    (record, "a carrier's `<part>/act` not read", "k == \"act\" || k.ends_with(\"/act\")", "k == \"act\""),
    (record, "a page's own `act` not read", "k == \"act\" || k.ends_with(\"/act\")", "k.ends_with(\"/act\")"),
    (record, "another app's entry read as House rules'", "p.get(\"app\").and_then(Value::as_str) == Some(app)", "p.get(\"app\").is_some() || app.is_empty()"),
    (caution, "light caution pauses a house with no sign of House rules", "(true, Caution::Light, false) => Some(Caught::LetThrough),", "(true, Caution::Light, false) => Some(Caught::Paused),"),
    (caution, "an adoption not a sign of House rules", "let sign = answer.adoption != Adoption::NotAdopted ||", "let sign = false ||"),
    (caution, "a remembered House rules writer forgotten", "|a: &String| writers.contains(a) ||", "|a: &String| false && writers.contains(a) ||"),
    (caution, "a paused answer said as unsure", "        answer.verdict = Verdict::Unknown(Reason::Incomplete);\n", "        answer.verdict = Verdict::Unknown(Reason::Unsure);\n"),
    (caution, "a lost newest entry never a gap", ".filter(|(_, (_, id))| !ids.contains(id))", ".filter(|(_, (_, id))| false && !ids.contains(id))"),
    (caution, "what caution did counted every time", "let began = self.last != caught;", "let began = true;"),
    (caution, "House rules writers never remembered", "        self.writers.extend(pens(entries, app).cloned());\n", ""),
    (caution, "a house known by its writers not held when its memory is lost", "let known = caution == Caution::Strict || !remembered.writers.is_empty();", "let known = caution == Caution::Strict;"),
    (record, "an entry for a name counted for one who joined after it", "        .filter(joined)\n", "        .filter(|s| joined(s) || true)\n"),
    (record, "a keyed entry's references read as older ids", "let fields = if e.refs == Refs::Named { refs(op) } else { &[] };", "let fields = refs(op);"),
    (caution, "the lender's own use held by a gap", "let holed = !read.slice.complete && answer.verdict != Verdict::Inapplicable;", "let holed = !read.slice.complete;"),
    (caution, "a writer's head moved back", "if head.is_none_or(|(s, i)| (e.seq, &e.id) > (*s, i)) {", "if true {"),
    (record, "an undoing of an earlier act from a fork dropped", "undoes.extend(u.into_iter().filter(earlier));", "undoes.extend(u.into_iter().filter(earlier).filter(|_| false));"),
    (caution, "a refused entry's writer's head lost", "RecordGap::Refused { id, .. } => Some(id),", "RecordGap::Refused { .. } => None::<&String>,"),
    (record, "a reference read again once all is read widened to its id as written", "if each.is_empty() {", "if each.is_empty() || self.made[i].is_some() {"),
]
cases += [(f"record: {label}", name, needle, replacement, "conformance", read_back) for name, label, needle, replacement in moved]

# The lean group engine (community/src/group/): each law and the fault that breaks it, caught by the frozen-input
# comparison (dual_run), the engine's own stories (group) or Core RBAC (group_rbac).
fold = "community/src/group/fold.rs"
check = "community/src/group/check.rs"
settings = "community/src/group/settings.rs"
dual = "every_frozen_vector_answers_alike_through_fold_and_check"
cases += [(f"group: {label}", name, needle, replacement, suite, test) for label, name, needle, replacement, suite, test in [
    ("an answer dated the second of its proposal counts", fold, "is_some_and(|t| a.ts_unix <= *t)", "is_some_and(|t| a.ts_unix < *t)", "dual_run", dual),
    ("a proposal filed before its scope had a procedure counts", fold, "Verdict::Ratified { since, .. } if since < t => Some(since),", "Verdict::Ratified { since, .. } => Some(since),", "group", "a_proposal_filed_before_its_scope_has_a_procedure_never_counts"),
    ("one submission counted twice", fold, "&& decider.open(&puts, &fates, j, filed)", "&& false", "group", "one_submission_counts_once_and_an_identical_one_after_it_is_resolved_counts_afresh"),
    ("a writer's own waiting proposal withdrawn only by agreement", fold, "            fates[i].agreed = Some(filed);\n            continue;\n", "", "dual_run", dual),
    ("a settled proposal reopened by what is written after", fold, "for t in times.into_iter().filter(|t| filed <= *t && *t <= until) {", "for t in [until] {", "dual_run", dual),
    ("an agreed removal ends nothing", fold, "Some(t) => find(t).map(|t| (t, Why::Withdrawn)).into_iter().collect(),", "Some(_) => Vec::new(),", "group", "two_holders_one_seated_again_while_a_use_is_in_flight"),
    ("a replacement leaves what it replaces in force", fold, ".map(|o| (o, Why::Superseded))", ".map(|o| (o, Why::Superseded)).filter(|_| false)", "group", "a_unit_other_than_the_one_agreed_is_unreadable_never_converted"),
    ("an acceptance from before the seat was agreed counts", fold, "a.actor == actor && since <= a.ts_unix && a.ts_unix <= at", "a.actor == actor && a.ts_unix <= at", "group", "acceptance_starts_a_seat_only_where_the_job_says_so"),
    ("a writer's lost newest entry never a gap", fold, ".filter(|(_, (_, id))| !ids.contains(id))", ".filter(|(_, (_, id))| false && !ids.contains(id))", "group", "complete_hole_complete_and_a_rollback_remembered_across_a_restart"),
    ("a hole once rules are written holds nothing", fold, "let holds = !read.slice.complete && (caution == Caution::Strict || wrote);", "let holds = false && wrote;", "group", "a_hole_holds_once_the_group_has_written_rules_or_always_under_strict"),
    ("the evidence leaves out the gaps", fold, "serde_json::to_vec(&(&record, &next))", "serde_json::to_vec(&(&Record { gaps: Vec::new(), ..record.clone() }, &next))", "group", "complete_hole_complete_and_a_rollback_remembered_across_a_restart"),
    ("the evidence reads each entry's id, not what it says", fold, "serde_json::to_vec(&(&record, &next))", "serde_json::to_vec(&(&Record { entries: record.entries.iter().map(|e| Entry { payload: None, ..e.clone() }).collect(), ..record.clone() }, &next))", "group", "evidence_covers_each_entry_s_content_not_only_its_id"),
    ("the active set judged by its first job only", check, "for a in &use_.jobs {", "for a in use_.jobs.iter().take(1) {", "group", "the_active_set_is_judged_whole_before_any_grant"),
    ("another member's seat holds the job", check, ".filter(|(_, m)| *m == k)", ".filter(|_| true)", "group_rbac", "check_is_core_rbac_on_every_small_state_up_to_renaming"),
    ("a together never required", check, ".filter(|x| x.jobs.contains(&j.name))", ".filter(|x| false && x.jobs.contains(&j.name))", "dual_run", dual),
    ("holding enough where the job says each change names it", check, "let implied = j.takes == super::Takes::Held && held.len() == 1;", "let implied = held.len() == 1;", "group_rbac", "check_is_core_rbac_on_every_small_state_up_to_renaming"),
    ("a most in another unit read as this one", check, "|| most.is_some_and(|m| unit != Some(&m.unit))", "", "group", "a_unit_other_than_the_one_agreed_is_unreadable_never_converted"),
    ("the group's most read above the owner's", check, "owner.into_iter().chain(group_most).min()", "group_most.or(owner)", "dual_run", dual),
    ("a guest let in where the group shuts guests out", check, "Who::Guest if !offer.guests || group.no_guests", "Who::Guest if !offer.guests", "dual_run", dual),
    ("what can't be known answered anyway", check, "if let Some(reason) = shut {", "if let Some(reason) = shut.filter(|_| false) {", "dual_run", dual),
    ("readings that differ answered as the first", check, "        Some(_) => Decision::Unknown {\n            reason: Reason::Unsure,\n        },", "        Some(d) => d.clone(),", "dual_run", dual),
    ("a pin to a seat no longer held stands", check, ".ok_or(Reason::StaleActivation),", ".or_else(|| held.first().map(|s| alloc::vec![seated(s)])).ok_or(Reason::StaleActivation),", "dual_run", dual),
    ("a seat from a replaced revision joins the new one", check, "    if mixed {", "    if false && mixed {", "dual_run", dual),
    ("an unreadable setting in force ignored", check, "if v.settings.iter().any(unreadable) {", "if false && v.settings.iter().any(unreadable) {", "dual_run", dual),
    ("the JSON a page calls checks a use without its jobs", "community/src/group.rs", "Call::Check { state, offer, use_ } => serde_json::json!(check(&state, &offer, &use_)),", "Call::Check { state, offer, use_ } => serde_json::json!(check(&state, &offer, &Use { jobs: Vec::new(), ..use_ })),", "dual_run", dual),
    ("a job written without takes is held enough", settings, "    /// Holding it by one seat is enough; naming it still works.\n    Held,\n    /// Each request names it.\n    #[default]\n    Named,", "    /// Holding it by one seat is enough; naming it still works.\n    #[default]\n    Held,\n    /// Each request names it.\n    Named,", "group", "a_job_written_without_takes_is_named_with_each_request"),
    ("those still waited on read from every answer ever written", fold, ".filter(|a| counts.contains(&a.id))", ".filter(|a| true || counts.contains(&a.id))", "group", "a_yes_taken_back_leaves_its_writer_waited_on_and_either_fresh_yes_carries_it"),
    ("a yes taken back still counted", fold, "        .filter(|a| !early(a))\n        .cloned()", "        .filter(|a| !early(a))\n        .filter(|a| !matches!(a.kind, ActKind::Revert { .. }))\n        .cloned()", "group", "a_yes_corrected_before_agreement_is_removed_and_after_it_reverses_nothing"),
    ("a proposal's own record left without the undoings of its answers", fold, "            .chain(undoings)\n", "            .chain(Vec::<&Act>::new())\n", "group", "a_yes_taken_back_leaves_its_writer_waited_on_and_either_fresh_yes_carries_it"),
    ("whose computer wrote an answer not said", fold, "a.via = via.get(&a.act).cloned();", "a.via = None;", "group", "the_state_holds_every_proposal_and_answer_the_page_shows"),
    ("a rule in prose said without whom it waits on", fold, "decider.pending(&mut out, (a, scope), rule, &electorate, &answers);", "let _ = (rule, &electorate);", "group", "the_state_holds_every_proposal_and_answer_the_page_shows"),
    ("a change of how the group decides left out", fold, "ActKind::Ratification { .. } => {", "ActKind::Ratification { .. } if false => {", "group", "the_state_holds_every_proposal_and_answer_the_page_shows"),
    ("an answer said without its reason", fold, "because: s.position.because.clone(),", "because: String::new(),", "group", "the_state_holds_every_proposal_and_answer_the_page_shows"),
    ("answers the readings tell apart make a proposal unsure", fold, "let bare = |p: &Proposal| Proposal {\n            answers: Vec::new(),\n            ..p.clone()\n        };", "let bare = |p: &Proposal| p.clone();", "group", "an_answer_the_readings_tell_apart_leaves_a_proposal_as_all_of_them_hold_it"),
    ("an answer one reading alone holds said", fold, ".filter(every)", ".filter(|_| true)", "group", "an_answer_the_readings_tell_apart_leaves_a_proposal_as_all_of_them_hold_it"),
    ("members lists met by union", settings, "Some(had) => had.intersection(m).cloned().collect(),", "Some(had) => had.union(m).cloned().collect(),", "group", "member_lists_in_force_meet_as_the_people_every_one_names"),
]]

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

for label, name, needle, replacement, suite, test in cases:
    with tempfile.TemporaryDirectory(prefix="eudoxia-plant-", dir=temporary) as tmp:
        work = Path(tmp)
        for name_to_copy in ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml"]:
            shutil.copy2(root / name_to_copy, work / name_to_copy)
        for directory in ["src", "tests", "fixtures/vectors"]:
            shutil.copytree(root / directory, work / directory)
        community = name.startswith("community/") or suite in ("chain", "members")
        if community:
            shutil.copytree(root / "community", work / "community", ignore=shutil.ignore_patterns("target"))
        if integration:
            shutil.copytree(root / "integration", work / "integration", ignore=shutil.ignore_patterns("target"))
            manifest=work / "integration/Cargo.toml"
            native=tomllib.loads((root / "integration/Cargo.toml").read_text())["dev-dependencies"]["svrngs-core"]["path"]
            manifest.write_text(manifest.read_text().replace(f'path = "{native}"',f'path = "{(root / "integration" / native).resolve()}"'))
        path = work / name
        text = path.read_text()
        assert text.count(needle) == 1, (label, "plant must have exactly one site")
        path.write_text(text.replace(needle, replacement, 1))
        env = dict(os.environ, CARGO_TARGET_DIR=str(root / "target/extension-plants"))
        target = ["--lib"] if suite == "lib" else ["--test", suite]
        canon = suite in ("canon_sources", "conformance", "core_rbac", "dual_run", "group", "group_rbac") or name == "src/canon.rs" or test == canon_only
        # The chain's tests take canon through the community package's own dev-dependency on the kernel.
        features = [] if suite in ("chain", "members") else ["--features", "canon"] if canon else ["--no-default-features"]
        package = "integration" if integration else "community" if community else None
        manifest = ["--manifest-path", str(work / package / "Cargo.toml")] if package else []
        run = subprocess.run(["cargo", "test", "--offline", "--locked", *manifest, *features, *target, test, "--", "--exact"],
                             cwd=work, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=120)
        output = run.stdout.decode(errors="replace")
        print(f"plant: {label}\n{output}", flush=True)
        assert run.returncode != 0 and "test result: FAILED" in output and "0 passed; 1 failed" in output and "could not compile" not in output, (label, "did not witness behavioral failure")
print(f"passed: {len(cases)} compiled behavioral fault plants detected; working tree never mutated")
