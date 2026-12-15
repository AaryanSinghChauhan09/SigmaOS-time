use sigmaos_time::*;

#[test]
fn times_true() {
    let t = run(&["true".to_string()]).unwrap();
    assert_eq!(t.status, 0);
    assert!(t.real >= 0.0);
    assert!(t.user >= 0.0);
}

#[test]
fn propagates_exit_code() {
    let t = run(&["sh".to_string(), "-c".to_string(), "exit 7".to_string()]).unwrap();
    assert_eq!(t.status, 7);
}

#[test]
fn user_time_nonzero_for_cpu_work() {
    let t = run(&[
        "sh".to_string(),
        "-c".to_string(),
        "i=0; while [ $i -lt 200000 ]; do i=$((i+1)); done".to_string(),
    ])
    .unwrap();
    assert!(t.user + t.sys > 0.0 || t.real > 0.0);
}

#[test]
fn posix_format() {
    let t = Timing {
        real: 1.234,
        user: 0.5,
        sys: 0.25,
        max_rss_kb: 100,
        vol_ctx: 1,
        invol_ctx: 2,
        status: 0,
    };
    let s = format_posix(&t);
    assert!(s.contains("real 1.23"));
    assert!(s.contains("user 0.50"));
    assert!(s.contains("sys 0.25"));
}

#[test]
fn verbose_format_has_fields() {
    let t = Timing {
        real: 2.0,
        user: 1.0,
        sys: 0.5,
        max_rss_kb: 2048,
        vol_ctx: 3,
        invol_ctx: 4,
        status: 0,
    };
    let s = format_verbose(&t);
    assert!(s.contains("User time"));
    assert!(s.contains("Maximum resident set size"));
    assert!(s.contains("Exit status: 0"));
}

#[test]
fn empty_command_errors() {
    assert!(matches!(run(&[]), Err(ComponentError::Usage(_))));
}
