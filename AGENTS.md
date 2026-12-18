# DoTo Facebook Video Manager
Keep Graph, credentials, snapshots, retries and transactions in Rust. UI via narrow Tauri IPC only. Graph v27.0. Never test real deletions, log tokens or persist plaintext secrets. Use fixture servers for tests. No batch. All requests use the shared Rust gate and SQLite cooldowns. Never bypass a manual pause or a live limit. Logical jobs keep their confirmed IDs while execution groups may shrink.
Run scripts/test.ps1 and scripts/build.ps1. Ship only after locked builds, safe recovery, tests and installer checks. Document any unverified Meta access.
