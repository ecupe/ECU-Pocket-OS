//! End-to-end tests of the `ecu` binary. Every test uses its own temporary
//! portable home so nothing touches the developer's machine.

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::TempDir;

const ABC_SHA256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

fn ecu(home: &TempDir) -> Command {
    let mut cmd = Command::cargo_bin("ecu").unwrap();
    cmd.env("ECU_HOME", home.path()).env("NO_COLOR", "1");
    cmd
}

#[test]
fn help_lists_commands_and_brand() {
    let home = TempDir::new().unwrap();
    ecu(&home)
        .arg("help")
        .assert()
        .success()
        .stdout(predicate::str::contains("MECU INTERACTIVE"))
        .stdout(predicate::str::contains("hash"))
        .stdout(predicate::str::contains("(Phase 8)"));
}

#[test]
fn no_command_without_tty_prints_help_not_tui() {
    let home = TempDir::new().unwrap();
    ecu(&home).assert().success().stdout(
        predicate::str::contains("COMMANDS").or(predicate::str::contains("C O M M A N D S")),
    );
}

#[test]
fn help_for_one_command() {
    let home = TempDir::new().unwrap();
    ecu(&home)
        .args(["help", "hash"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--verify"));
    ecu(&home).args(["help", "nope"]).assert().code(2);
}

#[test]
fn version_text_and_json() {
    let home = TempDir::new().unwrap();
    ecu(&home)
        .arg("version")
        .assert()
        .success()
        .stdout(predicate::str::contains(format!(
            "ECU Pocket OS v{} · MECU Interactive",
            env!("CARGO_PKG_VERSION")
        )));
    let out = ecu(&home).args(["version", "--json"]).output().unwrap();
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(v["channel"], "stable");
    assert_eq!(v["studio"], "MECU INTERACTIVE");
}

#[test]
fn inspect_json_schema() {
    let home = TempDir::new().unwrap();
    let out = ecu(&home).args(["inspect", "--json"]).output().unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["platform"]["os"], std::env::consts::OS);
    assert_eq!(v["platform"]["arch"], std::env::consts::ARCH);
    assert_eq!(v["home"]["mode"], "override");
    assert_eq!(v["terminal"]["interactive"], false);
}

#[test]
fn hash_match_mismatch_and_errors() {
    let home = TempDir::new().unwrap();
    let file = home.path().join("abc.txt");
    std::fs::write(&file, "abc").unwrap();

    ecu(&home)
        .arg("hash")
        .arg(&file)
        .assert()
        .success()
        .stdout(predicate::str::starts_with(ABC_SHA256));
    ecu(&home)
        .arg("hash")
        .arg(&file)
        .args(["--verify", &ABC_SHA256.to_uppercase()])
        .assert()
        .success();
    ecu(&home)
        .arg("hash")
        .arg(&file)
        .args([
            "--verify",
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("DOES NOT match"));
    // wrong length for algorithm
    ecu(&home)
        .arg("hash")
        .arg(&file)
        .args(["--verify", "abcd"])
        .assert()
        .code(1);
    // missing file
    ecu(&home)
        .args(["hash", "definitely-missing.bin"])
        .assert()
        .code(1);
    // bad algorithm is a usage error
    ecu(&home)
        .arg("hash")
        .arg(&file)
        .args(["--algo", "md5"])
        .assert()
        .code(2);

    let out = ecu(&home)
        .arg("hash")
        .arg(&file)
        .args(["--algo", "blake3", "--json"])
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["algorithm"], "blake3");
    assert_eq!(v["bytes"], 3);
}

#[test]
fn planned_commands_exit_3() {
    let home = TempDir::new().unwrap();
    for c in ["network", "vault", "ai"] {
        ecu(&home)
            .arg(c)
            .assert()
            .code(3)
            .stderr(predicate::str::contains("planned for Phase"));
    }
}

#[test]
fn dashboard_refuses_without_tty() {
    let home = TempDir::new().unwrap();
    ecu(&home).arg("dashboard").assert().code(2);
}

#[test]
fn settings_persist_only_in_home() {
    let home = TempDir::new().unwrap();
    ecu(&home)
        .args(["settings", "set", "theme", "neutral"])
        .assert()
        .success();
    ecu(&home)
        .args(["settings", "get", "theme"])
        .assert()
        .success()
        .stdout("neutral\n");
    ecu(&home)
        .args(["settings", "set", "theme", "rainbow"])
        .assert()
        .code(1);
    ecu(&home)
        .args(["settings", "set", "bogus", "1"])
        .assert()
        .code(1);
    let cfg = std::fs::read_to_string(home.path().join("data/config.toml")).unwrap();
    assert!(cfg.contains("theme = \"neutral\""));
}

#[test]
fn hardware_json_has_real_invariants() {
    let home = TempDir::new().unwrap();
    let out = ecu(&home).args(["hardware", "--json"]).output().unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["source"], "sysinfo");
    assert!(v["cpu"]["logical_cores"].as_u64().unwrap() >= 1);
    assert!(v["memory"]["total"].as_u64().unwrap() > 0);
}

#[test]
fn doctor_runs_clean_in_writable_home() {
    let home = TempDir::new().unwrap();
    let out = ecu(&home).args(["doctor", "--json"]).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(v.as_array().unwrap().iter().all(|c| c["status"] != "fail"));
}

/// Ephemeral mode: no override and no marker next to the test binary.
/// The command must succeed and must not create a data folder anywhere near
/// the executable.
#[test]
fn ephemeral_mode_writes_nothing() {
    let exe = assert_cmd::cargo::cargo_bin("ecu");
    let exe_dir = exe.parent().unwrap().to_path_buf();
    let before: Vec<_> = std::fs::read_dir(&exe_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    let out = Command::cargo_bin("ecu")
        .unwrap()
        .env_remove("ECU_HOME")
        .env("NO_COLOR", "1")
        .args(["inspect", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["home"]["mode"], "ephemeral");
    assert!(v["home"]["config"].is_null());
    let after: Vec<_> = std::fs::read_dir(&exe_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(
        before.len(),
        after.len(),
        "no files created next to the binary"
    );
}

/// Error messages can contain paths (and so user names); the persistent log
/// must never record them.
#[test]
fn failed_command_does_not_log_paths() {
    let home = TempDir::new().unwrap();
    let secret = home
        .path()
        .join("private-folder")
        .join("payroll-secret.xlsx");
    ecu(&home).arg("hash").arg(&secret).assert().code(1);
    let log = std::fs::read_to_string(home.path().join("data/logs/ecu.log")).unwrap();
    assert!(
        log.contains("command failed kind=io:NotFound"),
        "log: {log}"
    );
    assert!(
        !log.contains("payroll-secret"),
        "path leaked into log: {log}"
    );
    assert!(
        !log.contains("private-folder"),
        "path leaked into log: {log}"
    );
}

// ------------------------------------------------------------------ ecu sec

fn enable_network(home: &TempDir) {
    ecu(home)
        .args(["settings", "set", "network.enabled", "true"])
        .assert()
        .success();
}

#[test]
fn sec_hosts_is_opt_in() {
    let home = TempDir::new().unwrap();
    ecu(&home)
        .args(["sec", "hosts", "192.168.1.0/24"])
        .assert()
        .code(4)
        .stderr(predicate::str::contains("network features are disabled"))
        .stderr(predicate::str::contains(
            "ecu settings set network.enabled true",
        ));
}

#[test]
fn sec_hosts_policy_refusals_send_nothing() {
    let home = TempDir::new().unwrap();
    enable_network(&home);
    for (range, why) in [
        ("8.8.8.0/30", "public range"),
        ("10.0.0.0/8", "the limit is 65534"),
        ("224.0.0.0/30", "never swept"),
    ] {
        ecu(&home)
            .args(["sec", "hosts", range])
            .assert()
            .code(4)
            .stderr(predicate::str::contains(why));
    }
    // Reserved space stays refused even with --allow-public.
    ecu(&home)
        .args(["sec", "hosts", "224.0.0.0/30", "--allow-public"])
        .assert()
        .code(4);
}

#[test]
fn sec_hosts_usage_errors() {
    let home = TempDir::new().unwrap();
    enable_network(&home);
    ecu(&home)
        .args(["sec", "hosts", "not-a-range"])
        .assert()
        .code(2);
    ecu(&home)
        .args(["sec", "hosts", "fe80::/64"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("IPv6"));
    ecu(&home)
        .args(["sec", "hosts", "10.0.0.0/30", "--concurrency", "0"])
        .assert()
        .code(2);
    ecu(&home)
        .args(["sec", "hosts", "10.0.0.0/30", "--retries", "9"])
        .assert()
        .code(2);
}

/// Real ICMP to loopback. Some Linux hosts disable unprivileged ICMP
/// (`net.ipv4.ping_group_range`); ECU must then fail clearly, never escalate.
#[test]
fn sec_hosts_loopback_live() {
    let home = TempDir::new().unwrap();
    enable_network(&home);
    let out = ecu(&home)
        .args([
            "sec",
            "hosts",
            "127.0.0.1/32",
            "--json",
            "--timeout-ms",
            "2000",
        ])
        .output()
        .unwrap();
    match out.status.code() {
        Some(0) => {
            let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
            assert_eq!(v["class"], "loopback");
            assert_eq!(v["hosts_scanned"], 1);
            assert_eq!(v["responded"], 1, "loopback should answer: {v}");
            assert_eq!(v["results"][0]["ip"], "127.0.0.1");
        }
        Some(1) => {
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(
                err.contains("ICMP is unavailable"),
                "unexpected failure: {err}"
            );
        }
        other => panic!(
            "unexpected exit {other:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        ),
    }
    // The log never records addresses.
    let log = std::fs::read_to_string(home.path().join("data/logs/ecu.log")).unwrap_or_default();
    assert!(!log.contains("127.0.0.1"), "address leaked into log: {log}");
}

#[test]
fn settings_lists_network_opt_in() {
    let home = TempDir::new().unwrap();
    ecu(&home)
        .args(["settings", "get", "network.enabled"])
        .assert()
        .success()
        .stdout("false\n");
    ecu(&home)
        .args(["settings"])
        .assert()
        .success()
        .stdout(predicate::str::contains("network.enabled"));
}

// ------------------------------------------------------------------ ecu dev / files

#[test]
fn dev_json_from_stdin_keeps_key_order() {
    let home = TempDir::new().unwrap();
    ecu(&home)
        .args(["dev", "json", "minify"])
        .write_stdin("{ \"z\": 1,\n  \"a\": [true] }")
        .assert()
        .success()
        .stdout("{\"z\":1,\"a\":[true]}\n");
    ecu(&home)
        .args(["dev", "json", "validate"])
        .write_stdin("{\"a\": 1,}")
        .assert()
        .code(1)
        .stderr(predicate::str::contains("line 1, column 9"));
}

#[test]
fn dev_xml_and_regex_exit_codes() {
    let home = TempDir::new().unwrap();
    ecu(&home)
        .args(["dev", "xml", "validate", "<a><b/></a>"])
        .assert()
        .success();
    ecu(&home)
        .args(["dev", "xml", "validate", "<a><b></a>"])
        .assert()
        .code(1);
    ecu(&home)
        .args(["dev", "regex", r"\d+", "port 8006 and 22"])
        .assert()
        .success()
        .stdout(predicate::str::contains("8006"));
    ecu(&home)
        .args(["dev", "regex", "zzz", "abc"])
        .assert()
        .code(1);
    ecu(&home)
        .args(["dev", "regex", "(unclosed", "abc"])
        .assert()
        .code(2);
}

#[test]
fn dev_encode_decode_and_binary_safety() {
    let home = TempDir::new().unwrap();
    ecu(&home)
        .args(["dev", "encode", "base64", "ECU"])
        .assert()
        .success()
        .stdout("RUNV\n");
    ecu(&home)
        .args(["dev", "decode", "hex", "4543 55"])
        .assert()
        .success()
        .stdout("ECU\n");
    // Binary output is never dumped to the terminal.
    ecu(&home)
        .args(["dev", "decode", "base64", "AP8="])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("--out"));
    let out = home.path().join("bin.dat");
    ecu(&home)
        .args(["dev", "decode", "base64", "AP8=", "--out"])
        .arg(&out)
        .assert()
        .success();
    assert_eq!(std::fs::read(&out).unwrap(), vec![0x00, 0xff]);
    // --out never overwrites without --force.
    ecu(&home)
        .args(["dev", "decode", "base64", "AA==", "--out"])
        .arg(&out)
        .assert()
        .code(1);
    assert_eq!(std::fs::read(&out).unwrap(), vec![0x00, 0xff]);
}

#[test]
fn files_summary_json() {
    let home = TempDir::new().unwrap();
    let dir = home.path().join("tree");
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join("a.iso"), vec![0u8; 3000]).unwrap();
    std::fs::write(dir.join("sub/b.txt"), "hello").unwrap();
    let out = ecu(&home)
        .arg("files")
        .arg(&dir)
        .arg("--json")
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["files"], 2);
    assert_eq!(v["bytes"], 3005);
    assert!(v["largest"][0]["path"].as_str().unwrap().ends_with("a.iso"));
}

// ------------------------------------------------------------------ ecu notes

#[test]
fn notes_lifecycle_on_the_drive() {
    let home = TempDir::new().unwrap();
    ecu(&home)
        .args(["notes", "new", "Home lab", "--text", "pve at 192.168.1.10"])
        .assert()
        .success()
        .stdout(predicate::str::contains("home-lab"));
    ecu(&home)
        .args(["notes", "new", "Minecraft"])
        .write_stdin("server on 11\n")
        .assert()
        .success();
    ecu(&home)
        .args(["notes", "append", "home-lab", "router 192.168.1.1"])
        .assert()
        .success();
    ecu(&home)
        .args(["notes", "show", "home-lab"])
        .assert()
        .success()
        .stdout("# Home lab\n\npve at 192.168.1.10\nrouter 192.168.1.1\n");
    ecu(&home)
        .args(["notes", "search", "ROUTER"])
        .assert()
        .success()
        .stdout(predicate::str::contains("home-lab"));
    ecu(&home)
        .args(["notes", "search", "nothing-matches"])
        .assert()
        .code(1);
    let out = ecu(&home)
        .args(["notes", "list", "--json"])
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v.as_array().unwrap().len(), 2);
    assert!(
        home.path().join("data/notes/home-lab.md").is_file(),
        "plain Markdown on the drive"
    );

    // export -> import into a second home
    let export = home.path().join("notes.json");
    ecu(&home)
        .arg("notes")
        .arg("export")
        .arg(&export)
        .assert()
        .success();
    ecu(&home)
        .arg("notes")
        .arg("export")
        .arg(&export)
        .assert()
        .code(1); // no overwrite without --force
    let other = TempDir::new().unwrap();
    ecu(&other)
        .arg("notes")
        .arg("import")
        .arg(&export)
        .assert()
        .success()
        .stdout(predicate::str::contains("2 added"));

    ecu(&home)
        .args(["notes", "rm", "minecraft"])
        .assert()
        .success();
    assert!(!home.path().join("data/notes/minecraft.md").exists());
    assert!(
        std::fs::read_dir(home.path().join("data/notes/.trash"))
            .unwrap()
            .count()
            == 1,
        "moved to trash, not erased"
    );
    ecu(&home)
        .args(["notes", "show", "../config"])
        .assert()
        .code(1);
}

#[test]
fn notes_need_a_portable_home() {
    let out = Command::cargo_bin("ecu")
        .unwrap()
        .env_remove("ECU_HOME")
        .env("NO_COLOR", "1")
        .args(["notes", "list"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(4));
    assert!(String::from_utf8_lossy(&out.stderr).contains("ephemeral"));
}

// ------------------------------------------------------------------ ecu home

#[test]
fn home_profiles_on_the_drive() {
    let home = TempDir::new().unwrap();
    ecu(&home)
        .args([
            "home",
            "add",
            "pve",
            "root@192.168.1.10",
            "--kind",
            "proxmox",
        ])
        .assert()
        .success();
    ecu(&home)
        .args([
            "home",
            "add",
            "mc",
            "minecraft@192.168.1.11:2222",
            "--kind",
            "minecraft",
        ])
        .assert()
        .success();
    ecu(&home)
        .args(["home", "add", "pve", "x"])
        .assert()
        .code(1); // duplicate
    // Rejected by the argument parser (it looks like a flag)...
    ecu(&home)
        .args(["home", "add", "evil", "-oProxyCommand=calc"])
        .assert()
        .code(2);
    // ...and, if smuggled past it with `--`, by ECU's own validator.
    ecu(&home)
        .args(["home", "add", "evil", "--", "-oProxyCommand=calc"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("hostname or IP"));
    ecu(&home)
        .args(["home", "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("root@192.168.1.10"))
        .stdout(predicate::str::contains("https://192.168.1.10:8006"));
    ecu(&home)
        .args(["home", "show", "mc"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "ssh -p 2222 -- minecraft@192.168.1.11",
        ));
    let text = std::fs::read_to_string(home.path().join("data/homelab.toml")).unwrap();
    assert!(text.contains("name = \"pve\"") && !text.to_lowercase().contains("password ="));
    ecu(&home).args(["home", "rm", "mc"]).assert().success();
    ecu(&home).args(["home", "show", "mc"]).assert().code(1);
}

#[test]
fn home_refuses_passwords_in_the_profiles_file() {
    let home = TempDir::new().unwrap();
    std::fs::create_dir_all(home.path().join("data")).unwrap();
    std::fs::write(
        home.path().join("data/homelab.toml"),
        "[[host]]\nname = \"pve\"\nhost = \"10.0.0.1\"\npassword = \"hunter2\"\n",
    )
    .unwrap();
    ecu(&home)
        .args(["home", "list"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("never stores passwords"));
}

#[test]
fn home_network_commands_are_opt_in() {
    let home = TempDir::new().unwrap();
    ecu(&home)
        .args(["home", "add", "pve", "root@192.168.1.10"])
        .assert()
        .success();
    for args in [
        &["home", "ssh", "pve"][..],
        &["home", "open", "pve"],
        &["home", "check"],
    ] {
        ecu(&home)
            .args(args)
            .assert()
            .code(4)
            .stderr(predicate::str::contains("network features are disabled"));
    }
}

#[test]
fn home_check_against_a_local_listener() {
    let home = TempDir::new().unwrap();
    enable_network(&home);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    ecu(&home)
        .args(["home", "add", "local"])
        .arg(format!("127.0.0.1:{port}"))
        .assert()
        .success();
    ecu(&home)
        .args(["home", "check", "local", "--timeout-ms", "2000"])
        .assert()
        .success()
        .stdout(predicate::str::contains(format!("ssh:{port} open")));
    drop(listener);
}
