//! canon's own calls on the canon `decide` reads, for a page's rules that are not lend rules, so a page carries one
//! canon: an act minted, the whole derived state, how a scope makes its rules, and where a person stands. Each answer
//! is canon-core's; the request and answer shapes are the ones svrngs's House rules page asked of canon 0.5.0 (svrngs
//! apps/canon/build/src/lib.rs), so the page changes only where canon's own answers changed.
use canon_core::{Act, ActKind, Log, Scope, Seat};
use serde::Deserialize;
use serde_json::{json, Value};

/// One question, by `call`. `acts` is canon's wire form, one act per line; `now` is the fold's clock, the last act's
/// time when absent.
#[derive(Deserialize)]
#[serde(tag = "call", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    /// The whole derived state: every rule, proposal and its status.
    Derive { acts: String, now: Option<i64> },
    /// How a scope makes its rules now (`None` is the whole canon).
    Rule {
        acts: String,
        scope: Option<String>,
        now: Option<i64>,
    },
    /// Where a person stands toward governing a scope at `now`.
    Seat {
        acts: String,
        actor: String,
        scope: Option<String>,
        now: Option<i64>,
    },
    /// An act minted by canon, its id content-addressed, in the wire form.
    Act {
        kind: Value,
        ts_unix: i64,
        actor: String,
    },
}

/// Answer one request: `{"ok": …}` or `{"error": "…"}`, never a default.
pub fn respond(request: &[u8]) -> String {
    let answer = serde_json::from_slice::<Request>(request)
        .map_err(|e| format!("not a request canon reads: {e}"))
        .and_then(answer);
    match answer {
        Ok(v) => json!({ "ok": v }),
        Err(e) => json!({ "error": e }),
    }
    .to_string()
}

fn answer(r: Request) -> Result<Value, String> {
    let fold = |acts: &str, now: Option<i64>| {
        let log = Log::parse(acts).map_err(|e| e.to_string())?;
        Ok::<_, String>(match now {
            Some(t) => log.derive_at(t),
            None => log.derive(),
        })
    };
    let scope = |s: Option<String>| match s {
        None => Ok(None),
        Some(s) => Scope::new(&s)
            .map(Some)
            .ok_or_else(|| format!("`{s}` is not a scope")),
    };
    match r {
        Request::Derive { acts, now } => to_json(&fold(&acts, now)?),
        Request::Rule {
            acts,
            scope: s,
            now,
        } => {
            let canon = fold(&acts, now)?;
            let s = scope(s)?;
            let at = now.unwrap_or(i64::MAX);
            let rule = canon.ratification_for_at(s.as_ref(), at);
            Ok(json!({
                "rule": to_json(rule)?,
                "name": rule.name(),
                "prose": rule.prose(),
                "governs": to_json(&canon.governs_at(s.as_ref(), at))?,
            }))
        }
        Request::Seat {
            acts,
            actor,
            scope: s,
            now,
        } => {
            let canon = fold(&acts, now)?;
            let seat = canon.seat(&actor, scope(s)?.as_ref(), now.unwrap_or(i64::MAX));
            Ok(json!(match seat {
                Seat::Held => "held",
                Seat::Open => "open",
                Seat::Lacking => "lacking",
            }))
        }
        Request::Act {
            kind,
            ts_unix,
            actor,
        } => {
            let kind: ActKind = serde_json::from_value(kind).map_err(|e| e.to_string())?;
            Ok(json!(
                Log::from_acts(vec![Act::new(kind, ts_unix, actor)]).render()
            ))
        }
    }
}

fn to_json(v: &impl serde::Serialize) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(request: Value) -> Value {
        let mut answer: Value =
            serde_json::from_str(&respond(request.to_string().as_bytes())).unwrap();
        answer
            .get_mut("ok")
            .map(Value::take)
            .unwrap_or_else(|| panic!("{answer}"))
    }

    /// An act minted here is canon-core's own line: its id and wire form are `Act::new`'s, which `decide` reads.
    #[test]
    fn an_act_is_minted_as_canon_mints_it() {
        let kind = json!({"op":"assert","text":"Quiet hours are 10pm to 7am."});
        let line =
            ok(json!({"call":"act","kind":kind,"ts_unix":1_792_000_000,"actor":"human:kim"}));
        let act = Act::new(
            serde_json::from_value(kind).unwrap(),
            1_792_000_000,
            "human:kim",
        );
        assert_eq!(
            line.as_str().unwrap().trim(),
            Log::from_acts(vec![act.clone()]).render().trim()
        );
        let read: Value = serde_json::from_str(line.as_str().unwrap()).unwrap();
        assert_eq!(read["id"], json!(act.id.to_string()));
    }

    /// A rule asserted and folded is canon's commitment; the house's rule and a person's seat are canon's too.
    #[test]
    fn a_fold_a_rule_and_a_seat_are_canons() {
        let mint = |kind: Value, ts: i64, actor: &str| {
            ok(json!({"call":"act","kind":kind,"ts_unix":ts,"actor":actor}))
                .as_str()
                .unwrap()
                .trim()
                .to_string()
        };
        let grant = json!({"op":"grant","holder":"human:kim","scope":"house"});
        let lines = [
            mint(
                json!({"op":"grant","holder":"house:g","scope":"house"}),
                0,
                "house:g",
            ),
            mint(grant, 1, "house:g"),
            mint(
                json!({"op":"assert","text":"Quiet hours."}),
                10,
                "human:kim",
            ),
        ]
        .join("\n");
        let canon = ok(json!({"call":"derive","acts":lines,"now":20}));
        let c = &canon["commitments"][0];
        assert_eq!(
            (&c["text"], &c["actor"]),
            (&json!("Quiet hours."), &json!("human:kim"))
        );
        let rule = ok(json!({"call":"rule","acts":lines,"now":20}));
        assert!(
            rule["prose"].is_string() && rule["name"].is_string(),
            "{rule}"
        );
        let seat =
            ok(json!({"call":"seat","acts":lines,"actor":"human:kim","scope":"house","now":20}));
        assert_eq!(seat, json!("held"));
    }

    /// A refusal is said, never defaulted: an unreadable record, an unknown call, an act canon can't read.
    #[test]
    fn a_refusal_is_said() {
        for request in [
            json!({"call":"derive","acts":"{\"v\":99}"}),
            json!({"call":"replay","seed":"","scenario":""}),
            json!({"call":"act","kind":{"text":"no op"},"ts_unix":1,"actor":"human:kim"}),
        ] {
            let answer: Value =
                serde_json::from_str(&respond(request.to_string().as_bytes())).unwrap();
            assert!(
                answer["error"].is_string() && answer.get("ok").is_none(),
                "{request}: {answer}"
            );
        }
    }
}
