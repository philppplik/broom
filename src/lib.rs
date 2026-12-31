//! Broom library: every module used by the terminal UI and CLI, exposed for the desktop app.
//! https://github.com/philppplik/broom  ·  MIT

// Parts of the API are only used on some operating systems.
#![allow(dead_code)]

pub mod about;
pub mod backups;
pub mod boot;
pub mod clean;
pub mod doctor;
pub mod dupes;
pub mod explain;
pub mod game;
pub mod hash;
pub mod history;
pub mod install;
pub mod locks;
pub mod manifest;
pub mod monitor;
pub mod netdiag;
pub mod palette;
pub mod plan;
pub mod profile;
pub mod quick;
pub mod report;
pub mod report_html;
pub mod rules;
pub mod schedule;
pub mod session;
pub mod settings;
pub mod smart;
pub mod timeline;
pub mod tree;
pub mod treemap;
pub mod tui;
pub mod tweaks;
pub mod uninstall;
pub mod update;
pub mod updates;
pub mod util;
