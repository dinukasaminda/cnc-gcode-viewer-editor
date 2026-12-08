//! MCP protocol and tool contract tests over the in-process server.
use dpo_mcp::workspace::Workspace;
use dpo_mcp::{Server, PROTOCOL_VERSIONS};
use serde_json::{json, Value};

fn server(root: &std::path::Path, read_only: bool) -> Server {
    Server::new(Workspace::open(root, read_only).expect("workspace"))
}

fn send(server: &mut Server, message: Value) -> Option<Value> {
    server
        .handle_line(&message.to_string())
        .map(|line| serde_json::from_str(&line).expect("reply is JSON"))
}

fn call(server: &mut Server, tool: &str, arguments: Value) -> (bool, Value) {
    let reply = send(
        server,
        json!({"jsonrpc": "2.0", "id": 9, "method": "tools/call",
               "params": {"name": tool, "arguments": arguments}}),
    )
    .expect("reply");
    let result = &reply["result"];
    let text = result["content"][0]["text"].as_str().expect("text");
    let parsed: Value = serde_json::from_str(text).expect("text is JSON");
    assert_eq!(parsed, result["structuredContent"]);
    (result["isError"] == false, parsed)
}

#[test]
fn handshake_lists_tools_and_follows_json_rpc() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut s = server(dir.path(), false);
    let init = send(
        &mut s,
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
               "params": {"protocolVersion": "2025-03-26", "capabilities": {},
                          "clientInfo": {"name": "test", "version": "1"}}}),
    )
    .expect("init");
    assert_eq!(init["id"], 1);
    assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
    assert!(init["result"]["capabilities"]["tools"].is_object());
    let unknown = send(
        &mut s,
        json!({"jsonrpc": "2.0", "id": 2, "method": "initialize",
               "params": {"protocolVersion": "1999-01-01"}}),
    )
    .expect("init");
    assert_eq!(unknown["result"]["protocolVersion"], PROTOCOL_VERSIONS[0]);
    assert!(send(
        &mut s,
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
    )
    .is_none());
    let tools = send(
        &mut s,
        json!({"jsonrpc": "2.0", "id": "t", "method": "tools/list"}),
    )
    .expect("tools");
    let names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .expect("array")
        .iter()
        .map(|t| t["name"].as_str().expect("name"))
        .collect();
    for expected in [
        "dpo_get_capabilities",
        "dpo_robot_simulate_gait",
        "dpo_robot_import_parts",
        "dpo_robot_blender_script",
    ] {
        assert!(names.contains(&expected), "{expected}");
    }
    for tool in tools["result"]["tools"].as_array().expect("array") {
        assert_eq!(tool["inputSchema"]["type"], "object", "{}", tool["name"]);
    }
    let parse = s.handle_line("{not json").expect("parse error");
    assert!(parse.contains("-32700"));
    let missing = send(
        &mut s,
        json!({"jsonrpc": "2.0", "id": 3, "method": "no/such"}),
    )
    .expect("reply");
    assert_eq!(missing["error"]["code"], -32601);
    let batch = send(
        &mut s,
        json!([{"jsonrpc": "2.0", "id": 4, "method": "ping"}]),
    )
    .expect("reply");
    assert_eq!(batch["error"]["code"], -32600);
    let ping = send(&mut s, json!({"jsonrpc": "2.0", "id": 5, "method": "ping"})).expect("ping");
    assert_eq!(ping["result"], json!({}));
}

#[test]
fn robot_tools_run_end_to_end_inside_the_workspace() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut s = server(dir.path(), false);
    let (ok, demo) = call(&mut s, "dpo_robot_create_demo", json!({"out": "walker"}));
    assert!(ok, "{demo}");
    assert_eq!(demo["result"]["parts"], 11);
    let (ok, inspect) = call(&mut s, "dpo_robot_inspect", json!({"robot": "walker"}));
    assert!(ok, "{inspect}");
    assert_eq!(inspect["result"]["legs"].as_array().expect("legs").len(), 4);
    let (ok, gait) = call(
        &mut s,
        "dpo_robot_simulate_gait",
        json!({"robot": "walker/robot.json", "gait": {"period_s": 3.0}, "samples": 48}),
    );
    assert!(ok, "{gait}");
    assert_eq!(gait["result"]["feasible"], true, "{gait}");
    assert!(gait["provenance"]["measurement_class"]
        .as_str()
        .expect("class")
        .starts_with("simulated"));
    let (ok, best) = call(
        &mut s,
        "dpo_robot_optimize_gait",
        json!({"robot": "walker", "budget": 30, "seed": 3, "save_gait": "best_gait.json"}),
    );
    assert!(ok, "{best}");
    assert!(dir.path().join("best_gait.json").is_file());
    let (ok, motors) = call(&mut s, "dpo_robot_size_motors", json!({"robot": "walker"}));
    assert!(ok, "{motors}");
    assert_eq!(
        motors["result"]["joints"].as_array().expect("rows").len(),
        10
    );
    let (ok, pid) = call(
        &mut s,
        "dpo_robot_tune_pid",
        json!({"robot": "walker", "joint": "head_yaw", "target_deg": 30, "budget": 12}),
    );
    assert!(ok, "{pid}");
    assert!(pid["result"]["cost_after"].as_f64() <= pid["result"]["cost_before"].as_f64());
    let (ok, script) = call(
        &mut s,
        "dpo_robot_blender_script",
        json!({"folder": "walker", "which": "export"}),
    );
    assert!(ok, "{script}");
    assert!(script["result"]["script"]
        .as_str()
        .expect("script")
        .contains("to_mesh_clear"));
    let (ok, copy) = call(
        &mut s,
        "dpo_robot_import_parts",
        json!({"edited": "walker", "out": "walker_copy"}),
    );
    assert!(ok, "{copy}");
    assert_eq!(copy["result"]["changed"], json!([]));
}

#[test]
fn paths_stay_inside_the_workspace_and_nothing_is_overwritten() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().join("ws");
    let outside = dir.path().join("outside");
    std::fs::create_dir(&outside).expect("outside");
    let mut s = server(&root, false);
    let (ok, _) = call(&mut s, "dpo_robot_create_demo", json!({"out": "walker"}));
    assert!(ok);
    for out in [
        "../escape",
        outside.to_str().expect("utf-8"),
        "walker",
        "missing/dir/x",
    ] {
        let (ok, error) = call(&mut s, "dpo_robot_create_demo", json!({ "out": out }));
        assert!(!ok, "{out}");
        assert_eq!(error["ok"], false);
    }
    assert!(!dir.path().join("escape").exists());
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&outside, root.join("link")).expect("symlink");
        let (ok, error) = call(&mut s, "dpo_robot_create_demo", json!({"out": "link/w"}));
        assert!(!ok);
        assert_eq!(error["error"]["class"], "UNAUTHORIZED_PATH");
        assert!(!outside.join("w").exists());
    }
    let (ok, error) = call(
        &mut s,
        "dpo_robot_inspect",
        json!({"robot": "walker", "x": 1}),
    );
    assert!(!ok);
    assert_eq!(error["error"]["class"], "INVALID_INPUT");
    let mut read_only = server(&root, true);
    let (ok, error) = call(
        &mut read_only,
        "dpo_robot_create_demo",
        json!({"out": "w2"}),
    );
    assert!(!ok);
    assert_eq!(error["error"]["class"], "UNAUTHORIZED_PATH");
    let (ok, _) = call(
        &mut read_only,
        "dpo_robot_inspect",
        json!({"robot": "walker"}),
    );
    assert!(ok, "reading still works");
}

#[test]
fn seated_robot_motions_sizing_and_fit_scripts() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut s = server(dir.path(), false);
    let (ok, demo) = call(
        &mut s,
        "dpo_robot_create_demo",
        json!({"out": "wave", "model": "axoten_wave_v1"}),
    );
    assert!(ok, "{demo}");
    let (ok, inspect) = call(&mut s, "dpo_robot_inspect", json!({"robot": "wave"}));
    assert!(ok);
    assert_eq!(
        inspect["result"]["motion_presets"]
            .as_array()
            .expect("presets")
            .len(),
        6
    );
    assert!(
        inspect["result"]["legs"].is_string(),
        "a seated robot has no walking legs"
    );
    let (ok, wave) = call(
        &mut s,
        "dpo_robot_simulate_motion",
        json!({"robot": "wave", "preset": "wave_hello", "samples": 120}),
    );
    assert!(ok, "{wave}");
    // The hand waves at the wrist (box proxies may graze the body here).
    assert!(wave["result"]["peak_speed_dps"]["right_wrist"].as_f64() > Some(100.));
    let (ok, look) = call(
        &mut s,
        "dpo_robot_simulate_motion",
        json!({"robot": "wave", "preset": "look_around", "samples": 120}),
    );
    assert!(ok && look["result"]["feasible"] == true, "{look}");
    let inline = json!({"name": "nod", "keyframes": [
        {"time_s": 0, "angles_deg": {}},
        {"time_s": 0.5, "angles_deg": {"head_yaw": 30}},
    ]});
    let (ok, nod) = call(
        &mut s,
        "dpo_robot_simulate_motion",
        json!({"robot": "wave", "motion": inline}),
    );
    assert!(ok, "{nod}");
    assert_eq!(nod["result"]["motion"], "nod");
    let (ok, both) = call(
        &mut s,
        "dpo_robot_simulate_motion",
        json!({"robot": "wave", "preset": "kick", "motion": inline}),
    );
    assert!(!ok, "{both}");
    let (ok, sizing) = call(
        &mut s,
        "dpo_robot_size_motors",
        json!({"robot": "wave", "motion_preset": "arms_turn"}),
    );
    assert!(ok, "{sizing}");
    assert_eq!(sizing["result"]["sized_for"], "motion arms_turn");
    std::fs::write(dir.path().join("model.glb"), b"glTF").expect("source");
    let mapping = json!({"head": ["tripo_part_0"], "tail": ["tripo_part_2"]});
    let (ok, fit) = call(
        &mut s,
        "dpo_robot_blender_fit_script",
        json!({"folder": "wave", "source": "model.glb", "mapping": mapping}),
    );
    assert!(ok, "{fit}");
    let script = fit["result"]["script"].as_str().expect("script");
    assert!(script.contains("\"head\": [\"tripo_part_0\"]") && script.contains("SCALE = 1000"));
    let (ok, _) = call(
        &mut s,
        "dpo_robot_blender_fit_script",
        json!({"folder": "wave", "source": "model.glb", "mapping": {"wing": ["x"]}}),
    );
    assert!(!ok, "unknown links are rejected");
}

#[test]
fn motion_fitting_and_robot_edits_write_new_files() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut s = server(dir.path(), false);
    let (ok, _) = call(
        &mut s,
        "dpo_robot_create_demo",
        json!({"out": "wave", "model": "axoten_wave_v1"}),
    );
    assert!(ok);
    let (ok, fit) = call(
        &mut s,
        "dpo_robot_fit_motion",
        json!({"robot": "wave", "preset": "kick", "samples": 80, "save_motion": "kick_fit.json"}),
    );
    assert!(ok, "{fit}");
    let amplitude = fit["result"]["amplitude"].as_f64().expect("amplitude");
    assert!(amplitude > 0. && amplitude < 1., "{fit}");
    assert_eq!(fit["result"]["fitted"]["feasible"], true);
    assert_eq!(
        fit["result"]["fitted"]["collision_geometry"],
        "link bounding boxes"
    );
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.path().join("kick_fit.json")).expect("saved"))
            .expect("motion JSON");
    assert_eq!(saved["name"], "kick (fitted)");
    let (ok, edited) = call(
        &mut s,
        "dpo_robot_edit",
        json!({"robot": "wave", "out": "wave_weighed",
               "link_masses_kg": {"head": 0.142, "body": 0.25},
               "joint_ratings": {"head_yaw": {"torque_nm": 0.18, "speed_dps": 500}}}),
    );
    assert!(ok, "{edited}");
    assert!((edited["result"]["total_mass_kg"].as_f64().expect("mass") - 0.552).abs() < 1e-9);
    assert!(dir.path().join("wave_weighed/robot.urdf").is_file());
    let (ok, inspect) = call(
        &mut s,
        "dpo_robot_inspect",
        json!({"robot": "wave_weighed"}),
    );
    assert!(ok);
    assert_eq!(inspect["result"]["links"][1]["mass_kg"], 0.142);
    let (ok, _) = call(
        &mut s,
        "dpo_robot_edit",
        json!({"robot": "wave", "out": "wave_bad", "link_masses_kg": {"wing": 1}}),
    );
    assert!(!ok);
    let (ok, _) = call(
        &mut s,
        "dpo_robot_edit",
        json!({"robot": "wave", "out": "wave_none"}),
    );
    assert!(!ok, "an edit needs changes");
}

#[test]
fn dhx_projects_export_validate_and_feed_every_robot_tool() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut s = server(dir.path(), false);
    let (ok, _) = call(
        &mut s,
        "dpo_robot_create_demo",
        json!({"out": "wave", "model": "axoten_wave_v1"}),
    );
    assert!(ok);
    let (ok, export) = call(
        &mut s,
        "dpo_robot_export_dhx",
        json!({"robot": "wave", "out": "wave.dhx", "name": "Wave"}),
    );
    assert!(ok, "{export}");
    assert!(dir.path().join("wave.dhx/docs/index.html").is_file());
    let (ok, valid) = call(
        &mut s,
        "dpo_robot_validate_dhx",
        json!({"project": "wave.dhx"}),
    );
    assert!(ok, "{valid}");
    assert_eq!(
        valid["result"]["joints"].as_array().expect("joints").len(),
        8
    );
    let (ok, motion) = call(
        &mut s,
        "dpo_robot_simulate_motion",
        json!({"robot": "wave.dhx", "preset": "look_around", "samples": 40}),
    );
    assert!(ok, "{motion}");
    assert!(dir.path().join("wave.dhx/project.py").is_file());
}

#[test]
#[ignore = "needs the CadQuery runtime (python3 scripts/setup_cadquery.py)"]
fn an_edited_dhx_project_runs_python_and_reports_the_line() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut s = server(dir.path(), false);
    let (ok, _) = call(
        &mut s,
        "dpo_robot_create_demo",
        json!({"out": "wave", "model": "axoten_wave_v1"}),
    );
    assert!(ok);
    let (ok, _) = call(
        &mut s,
        "dpo_robot_export_dhx",
        json!({"robot": "wave", "out": "wave.dhx"}),
    );
    assert!(ok);
    let project = dir.path().join("wave.dhx/project.py");
    let text = std::fs::read_to_string(&project).expect("project");
    let lines = text.lines().count();
    std::fs::write(
        &project,
        format!("{text}robot.servo(\"no_joint\", \"x\", 1, 1)\n"),
    )
    .expect("edit");
    let (ok, invalid) = call(
        &mut s,
        "dpo_robot_validate_dhx",
        json!({"project": "wave.dhx"}),
    );
    assert!(!ok, "{invalid}");
    let message = invalid["error"]["message"].as_str().expect("message");
    assert!(
        message.contains(&format!("project.py:{}", lines + 1)) && message.contains("no_joint"),
        "{message}"
    );
    // A valid edit (a comment) changes the sources, so Python runs again.
    std::fs::write(&project, format!("{text}# edited\n")).expect("restore");
    let (ok, valid) = call(
        &mut s,
        "dpo_robot_validate_dhx",
        json!({"project": "wave.dhx"}),
    );
    assert!(ok, "{valid}");
    assert_eq!(valid["result"]["ran_python"], true);
}
