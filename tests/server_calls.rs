//! The JSON calls the Python server makes (the `python` module's `call`): a day's board, deal or
//! hole from a seed, and the checks on it.

use game_engine::call;
use serde_json::{Value, json};

fn ok(request: Value) -> Value {
    let answer: Value = serde_json::from_str(&call(&request.to_string())).unwrap();
    assert!(answer.get("error").is_none(), "{request}: {answer}");
    answer["ok"].clone()
}

#[test]
fn a_seed_makes_the_same_bridges_board_and_its_solution_checks() {
    for seed in [1u64, 2, u64::MAX] {
        let ask = json!({"fn": "bridges.make", "args": {"seed": seed, "size": 8, "islands": 14, "max_bridges": 2}});
        let board = ok(ask.clone());
        assert_eq!(board, ok(ask));
        assert_eq!(board["unique"], true);
        let check = ok(json!({"fn": "bridges.check", "args": {
            "islands": board["islands"], "edges": board["edges"],
            "crosses": board["crosses"], "bridges": board["solution"]}}));
        assert_eq!(
            (&check["solved"], &check["legal"]),
            (&json!(true), &json!(true))
        );
    }
    assert!(
        call(r#"{"fn":"bridges.make","args":{"seed":1,"size":99,"islands":14,"max_bridges":2}}"#)
            .contains("error")
    );
}

#[test]
fn a_seed_deals_tube_sort_levels_and_the_pours_replay() {
    let ask = json!({"fn": "tube_sort.deal", "args": {"seed": 5, "colors": [4, 5, 6]}});
    let levels = ok(ask.clone());
    assert_eq!(levels, ok(ask));
    for level in levels.as_array().unwrap() {
        let done = ok(
            json!({"fn": "tube_sort.replay", "args": {"tubes": level["tubes"], "pours": level["solution"]}}),
        );
        assert_eq!(
            (&done["bad"], &done["sorted"]),
            (&json!(null), &json!(true))
        );
    }
    let tubes = levels[0]["tubes"].clone();
    let empty = tubes.as_array().unwrap().len() - 1;
    let refused =
        ok(json!({"fn": "tube_sort.replay", "args": {"tubes": tubes, "pours": [[empty, 0]]}}));
    assert_eq!(
        (&refused["bad"], &refused["sorted"]),
        (&json!(0), &json!(false))
    );
    assert!(
        call(
            &json!({"fn": "tube_sort.replay", "args": {"tubes": tubes, "pours": [[0, 99]]}})
                .to_string()
        )
        .contains("error")
    );
}

#[test]
fn a_seed_makes_a_golf_hole_with_an_ace_that_sinks() {
    for many in [false, true] {
        let made = ok(json!({"fn": "mini_golf.make", "args": {"seed": 3, "many": many}}));
        let (hole, ace) = (&made["hole"], &made["ace"]);
        let shot = ok(json!({"fn": "mini_golf.shot", "args": {
            "hole": hole, "ball": hole["tee"], "angle": ace["angle"], "power": ace["power"]}}));
        assert_eq!(shot["sunk"], true, "many={many}");
    }
}
