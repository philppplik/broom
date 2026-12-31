//! Backend tests: every read-only action the desktop UI calls must return usable JSON.

use super::*;

fn call(action: &str, params: Value) -> Value {
    dispatch(action, &params).unwrap_or_else(|e| panic!("{action} failed: {e}"))
}

#[test]
fn shell_and_settings_actions_work() {
    let s = call("state", json!({}));
    assert!(s["version"].as_str().unwrap().len() >= 5);
    assert_eq!(s["themes"].as_array().unwrap().len(), 10);
    assert!(s["data_dir"].is_string());
    let v = call("version", json!({}));
    assert_eq!(v["version"], s["version"]);
    let set = call("settings_get", json!({}));
    assert!(set["theme"].is_string());
    let about = call("about", json!({}));
    assert!(about["author"]["name"].is_string());
}

#[test]
fn dashboard_and_monitoring_actions_return_live_data() {
    let d = call("dashboard", json!({}));
    assert!(d["monitor"]["mem_total"].as_u64().unwrap() > 0);
    let ex = call("dashboard_extra", json!({}));
    assert!(ex["hardware"]["cpu"].is_string());
    assert!(ex["security"].is_object());
    let m = call("memory_info", json!({}));
    assert!(m["total"].as_u64().unwrap() > 0);
    let sec = call("doctor_security", json!({}));
    assert!(sec.is_object());
}

#[test]
fn clean_tweaks_uninstall_and_install_catalogs_load() {
    eprintln!("step clean_catalog");
    let c = call("clean_catalog", json!({}));
    assert!(c.as_array().unwrap().len() > 5);
    eprintln!("step tweaks_list");
    let t = call("tweaks_list", json!({}));
    assert!(t["tweaks"].as_array().unwrap().len() > 5);
    assert!(t["presets"].is_array());
    eprintln!("step uninstall_list");
    let u = call("uninstall_list", json!({ "measure": false }));
    assert!(u.is_array());
    eprintln!("step startup_list");
    let st = call("startup_list", json!({}));
    assert!(st.is_array());
    eprintln!("step install_catalog");
    let i = call("install_catalog", json!({}));
    assert!(i.as_array().unwrap().len() > 5);
    eprintln!("step backups_list");
    let b = call("backups_list", json!({}));
    assert!(b["quarantine"].is_array() && b["registry"].is_array() && b["journal"].is_array());
    eprintln!("step done");
}

#[test]
fn doctor_and_report_actions_work() {
    let d = call("doctor", json!({}));
    assert!(d["report"]["score"].is_number());
    assert!(d["actions"].as_array().unwrap().len() > 2);
    let md = call("report", json!({ "format": "markdown" }));
    assert!(md["text"].as_str().unwrap().contains("Broom"));
    let html = call("report", json!({ "format": "html", "theme": "nord" }));
    assert!(html["text"].as_str().unwrap().to_lowercase().contains("<!doctype html"));
    let f = call("freeup_analyze", json!({}));
    assert!(f["items"].is_array() && f["memory"].is_object());
}

#[test]
fn tool_actions_return_data() {
    let tree = call("tree", json!({ "path": "src", "top": 5 }));
    assert!(tree["entries"].is_array() && tree["largest"].is_array());
    let tm = call("treemap", json!({ "path": "src" }));
    assert!(tm["entries"].is_array());
    let locks = call("locks", json!({ "paths": ["Cargo.toml"] }));
    assert!(locks.is_array());
    let boot = call("boot", json!({}));
    assert!(boot["suggestions"].is_array() && boot["startup"].is_array());
    let h = call("history", json!({}));
    assert!(h["snapshots"].is_array());
    let sm = call("smart", json!({}));
    assert!(sm["disks"].is_array() && sm["trends"].is_array());
    let mf = call("manifest_info", json!({}));
    assert!(mf["path"].is_string());
    let ses = call("sessions", json!({}));
    assert!(ses.is_array());
    let pl = call("plans", json!({}));
    assert!(pl.as_array().unwrap().len() >= 2);
    let show = call("plan_show", json!({ "name": "weekly-care" }));
    assert!(show["steps"].is_array());
    let tl = call("timeline", json!({}));
    assert!(tl.is_array());
    let g = call("games_list", json!({}));
    assert!(g.is_array());
}

#[test]
fn rules_schedule_profiles_actions_work() {
    let r = call("rules_get", json!({}));
    assert!(r["protected"].is_array() && r["min_age"].is_array());
    let s = call("schedule_status", json!({}));
    assert!(s["installed"].is_boolean());
    let p = call("profiles_list", json!({}));
    assert_eq!(p["system"].as_array().unwrap().len(), 3);
    let show = call("profile_show", json!({ "key": "gaming" }));
    assert!(show["lines"].is_array());
}

#[test]
fn unknown_action_is_an_error() {
    assert!(dispatch("does-not-exist", &json!({})).is_err());
}
