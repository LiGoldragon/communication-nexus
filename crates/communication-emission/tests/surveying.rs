//! A room's whole state, as a homeserver answers it, read as its audience.

#![cfg(feature = "emitting")]

use communication_emission::{Access, Audience, Surveyable as _};
use serde_json::{Value, json};
use signal_communication_nexus::{MatrixFailure, UserId};

const MACHINE: &str = "@machine:example.org";
const LIVING: &str = "@li:example.org";

fn member(sender: &str, state_key: &str, membership: &str) -> Value {
    json!({
        "type": "m.room.member",
        "sender": sender,
        "state_key": state_key,
        "content": { "membership": membership }
    })
}

fn rule(join_rule: &str, history_visibility: &str) -> Vec<Value> {
    vec![
        json!({ "type": "m.room.create", "sender": MACHINE, "state_key": "", "content": {} }),
        json!({ "type": "m.room.join_rules", "sender": MACHINE, "state_key": "", "content": { "join_rule": join_rule } }),
        json!({ "type": "m.room.history_visibility", "sender": MACHINE, "state_key": "", "content": { "history_visibility": history_visibility } }),
    ]
}

fn state(mut events: Vec<Value>, members: Vec<Value>) -> Value {
    events.extend(members);
    Value::Array(events)
}

fn machine() -> UserId {
    UserId(MACHINE.into())
}

/// The room as the Nexus opens it: the machine joined, the living invited by
/// the machine. His account is read from the state key, not from the sender.
#[test]
fn the_room_as_opened_is_the_machine_and_the_living_closed_to_the_rest() {
    let answer = state(
        rule("invite", "shared"),
        vec![
            member(MACHINE, MACHINE, "join"),
            member(MACHINE, LIVING, "invite"),
        ],
    );
    assert_eq!(
        answer.audience(&machine()),
        Ok(Audience {
            user_id_vector: vec![UserId(LIVING.into()), UserId(MACHINE.into())],
            access: Access::Closed,
        })
    );
}

#[test]
fn an_account_invited_or_joined_is_in_the_audience_and_one_left_or_banned_is_not() {
    let answer = state(
        rule("knock", "joined"),
        vec![
            member(MACHINE, MACHINE, "join"),
            member(LIVING, LIVING, "join"),
            member(LIVING, "@guest:example.org", "invite"),
            member("@left:example.org", "@left:example.org", "leave"),
            member(MACHINE, "@banned:example.org", "ban"),
            member("@knocking:example.org", "@knocking:example.org", "knock"),
        ],
    );
    assert_eq!(
        answer.audience(&machine()),
        Ok(Audience {
            user_id_vector: vec![
                UserId("@guest:example.org".into()),
                UserId(LIVING.into()),
                UserId(MACHINE.into()),
            ],
            access: Access::Closed,
        })
    );
}

#[test]
fn a_room_anyone_may_join_or_read_is_open() {
    let members = || {
        vec![
            member(MACHINE, MACHINE, "join"),
            member(LIVING, LIVING, "join"),
        ]
    };
    for (join_rule, history_visibility) in [
        ("public", "shared"),
        ("restricted", "shared"),
        ("knock_restricted", "joined"),
        ("invite", "world_readable"),
        ("invite", "org.example.unknown"),
        ("org.example.unknown", "shared"),
    ] {
        assert_eq!(
            state(rule(join_rule, history_visibility), members())
                .audience(&machine())
                .map(|audience| audience.access),
            Ok(Access::Open),
            "{join_rule} {history_visibility}"
        );
    }
}

#[test]
fn a_state_without_the_machine_joined_is_unintelligible() {
    let invited = state(
        rule("invite", "shared"),
        vec![member(LIVING, MACHINE, "invite")],
    );
    assert!(matches!(
        invited.audience(&machine()),
        Err(MatrixFailure::Unintelligible(_))
    ));
    let empty = state(rule("invite", "shared"), vec![]);
    assert!(matches!(
        empty.audience(&machine()),
        Err(MatrixFailure::Unintelligible(_))
    ));
}

#[test]
fn a_member_without_a_state_key_or_a_membership_is_unintelligible() {
    let keyless = state(
        rule("invite", "shared"),
        vec![
            member(MACHINE, MACHINE, "join"),
            json!({ "type": "m.room.member", "sender": LIVING, "content": { "membership": "join" } }),
        ],
    );
    assert!(matches!(
        keyless.audience(&machine()),
        Err(MatrixFailure::Unintelligible(_))
    ));
    let unstated = state(
        rule("invite", "shared"),
        vec![
            member(MACHINE, MACHINE, "join"),
            json!({ "type": "m.room.member", "sender": LIVING, "state_key": LIVING, "content": {} }),
        ],
    );
    assert!(matches!(
        unstated.audience(&machine()),
        Err(MatrixFailure::Unintelligible(_))
    ));
}

#[test]
fn a_state_without_a_join_rule_or_history_visibility_is_unintelligible() {
    let members = vec![member(MACHINE, MACHINE, "join")];
    let mut ruleless = rule("invite", "shared");
    ruleless.remove(1);
    assert!(matches!(
        state(ruleless, members.clone()).audience(&machine()),
        Err(MatrixFailure::Unintelligible(_))
    ));
    let mut unseen = rule("invite", "shared");
    unseen.remove(2);
    assert!(matches!(
        state(unseen, members).audience(&machine()),
        Err(MatrixFailure::Unintelligible(_))
    ));
}

#[test]
fn an_answer_that_is_no_list_is_unintelligible() {
    assert!(matches!(
        json!({ "errcode": "M_FORBIDDEN" }).audience(&machine()),
        Err(MatrixFailure::Unintelligible(_))
    ));
}

#[test]
fn the_audience_is_the_same_whatever_the_order_of_the_state() {
    let events = state(
        rule("invite", "shared"),
        vec![
            member(MACHINE, MACHINE, "join"),
            member(MACHINE, LIVING, "invite"),
            member(LIVING, "@guest:example.org", "join"),
        ],
    );
    let mut reversed = events.as_array().unwrap().clone();
    reversed.reverse();
    let mut rotated = events.as_array().unwrap().clone();
    rotated.rotate_left(2);
    let audience = events.audience(&machine());
    assert!(audience.is_ok());
    assert_eq!(Value::Array(reversed).audience(&machine()), audience);
    assert_eq!(Value::Array(rotated).audience(&machine()), audience);
}

#[test]
fn a_rule_under_another_state_key_is_not_the_rooms() {
    let mut events = rule("invite", "shared");
    events.push(json!({ "type": "m.room.join_rules", "sender": MACHINE, "state_key": "elsewhere", "content": { "join_rule": "public" } }));
    events.push(json!({ "type": "m.room.history_visibility", "sender": MACHINE, "state_key": "elsewhere", "content": { "history_visibility": "world_readable" } }));
    assert_eq!(
        state(events, vec![member(MACHINE, MACHINE, "join")])
            .audience(&machine())
            .map(|audience| audience.access),
        Ok(Access::Closed)
    );
    let mut keyless = rule("invite", "shared");
    keyless.remove(1);
    keyless.push(json!({ "type": "m.room.join_rules", "sender": MACHINE, "content": { "join_rule": "invite" } }));
    assert!(matches!(
        state(keyless, vec![member(MACHINE, MACHINE, "join")]).audience(&machine()),
        Err(MatrixFailure::Unintelligible(_))
    ));
}

#[test]
fn two_events_under_one_key_are_unintelligible() {
    let mut twice = rule("invite", "shared");
    twice.push(json!({ "type": "m.room.join_rules", "sender": MACHINE, "state_key": "", "content": { "join_rule": "public" } }));
    assert!(matches!(
        state(twice, vec![member(MACHINE, MACHINE, "join")]).audience(&machine()),
        Err(MatrixFailure::Unintelligible(_))
    ));
    let doubled = state(
        rule("invite", "shared"),
        vec![
            member(MACHINE, MACHINE, "join"),
            member(MACHINE, "@guest:example.org", "invite"),
            member(MACHINE, "@guest:example.org", "leave"),
        ],
    );
    assert!(matches!(
        doubled.audience(&machine()),
        Err(MatrixFailure::Unintelligible(_))
    ));
}
